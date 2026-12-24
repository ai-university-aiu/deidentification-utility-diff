// Import the error helpers - Purpose: Bad data gives the right exit code
use crate::error_model::{error_model_configuration, error_model_input, error_model_schema, Outcome};
// Import the storage trait - Purpose: Every file is opened through it
use crate::storage_adapter::StorageAdapter;
// Import the strict parser - Purpose: Refuse repeated keys in data lines
use crate::strict_json::{strict_json_parse, StrictFailure};
// Import the map types - Purpose: Find values and names quickly
use std::collections::{HashMap, HashSet};
// Import reading traits - Purpose: Read line by line
use std::io::{BufRead, Read};
// Import the shared text type - Purpose: Keep each distinct value once
use std::rc::Rc;

// Define the largest value - Purpose: One cell may not exceed one mebibyte
const MAXIMUM_VALUE_BYTES: usize = 1 << 20;
// Define the largest line - Purpose: One line may not exceed eight mebibytes
const MAXIMUM_LINE_BYTES: u64 = 8 << 20;
// Define the column limit - Purpose: Bound memory use
const MAXIMUM_COLUMNS: usize = 2000;
// Define the marker of a missing value - Purpose: No dictionary reaches this number
const NULL_CODE: u32 = u32::MAX;

// Allow copies - Purpose: Limits travel with the settings
#[derive(Debug, Clone, Copy)]
// Define the structure called Limits - Purpose: The changeable size limits
pub struct Limits {
    // Field holding the byte limit - Purpose: Per data file
    pub maximum_input_bytes: u64,
    // Field holding the row limit - Purpose: Per table
    pub maximum_rows: usize,
}

// Define the structure called Column - Purpose: Each distinct value once and one small code per row
#[derive(Default)]
// Define its fields - Purpose: Name, dictionary and codes
pub struct Column {
    // Field holding the name - Purpose: Shown in reports
    pub name: String,
    // Field holding the distinct values in first appearance order - Purpose: Deterministic walking
    pub values: Vec<Rc<str>>,
    // Field holding the lookup - Purpose: Find the code of a value
    lookup: HashMap<Rc<str>, u32>,
    // Field holding one code per row - Purpose: The column contents
    codes: Vec<u32>,
}

// Implement the column - Purpose: Add and read values
impl Column {
    // Define a function called column_push with an optional value - Purpose: Add one row
    fn column_push(&mut self, value: Option<&str>) {
        // Choose the code - Purpose: Nulls have their own marker
        let code = match value {
            // Arm for a missing value - Purpose: Use the marker
            None => NULL_CODE,
            // Arm for a value - Purpose: Find or add it
            Some(text) => match self.lookup.get(text) {
                // Arm for a known value - Purpose: Reuse its code
                Some(code) => *code,
                // Arm for a new value - Purpose: Store it once
                None => {
                    // Make the shared text - Purpose: Both structures hold it
                    let shared: Rc<str> = Rc::from(text);
                    // Compute the code - Purpose: The next free number
                    let code = self.values.len() as u32;
                    // Remember the value - Purpose: In order
                    self.values.push(shared.clone());
                    // Remember the code - Purpose: For later rows
                    self.lookup.insert(shared, code);
                    // Use the new code - Purpose: For this row
                    code
                }
            },
        };
        // Store the code - Purpose: One per row
        self.codes.push(code);
    }
    // Define a function called column_value with a row number - Purpose: Read one cell
    pub fn column_value(&self, row: usize) -> Option<&str> { self.values.get(self.codes[row] as usize).map(|value| value.as_ref()) }
    // Define a function called column_rows - Purpose: Count the rows
    pub fn column_rows(&self) -> usize { self.codes.len() }
    // Define a function called column_present - Purpose: Walk the values that are not null
    pub fn column_present(&self) -> impl Iterator<Item = &str> { (0..self.codes.len()).filter_map(|row| self.column_value(row)) }
}

// Define the structure called Table - Purpose: Named columns of equal length
#[derive(Default)]
// Define its fields - Purpose: Columns and row count
pub struct Table {
    // Field holding the columns - Purpose: In file order
    pub columns: Vec<Column>,
    // Field holding the row count - Purpose: Also valid for a table with no columns
    pub rows: usize,
}

// Implement the table - Purpose: Find columns by name
impl Table {
    // Define a function called table_column with a name - Purpose: Look one column up
    pub fn table_column(&self, name: &str) -> Option<&Column> { self.columns.iter().find(|column| column.name == name) }
}

// Define a function called table_reader_line with a stream and a buffer - Purpose: Read one bounded line
fn table_reader_line(stream: &mut dyn BufRead, buffer: &mut Vec<u8>, location: &str) -> Outcome<bool> {
    // Empty the buffer - Purpose: Reuse its memory
    buffer.clear();
    // Read up to the line end - Purpose: Never past the limit
    let count = stream.take(MAXIMUM_LINE_BYTES + 1).read_until(b'\n', buffer).map_err(|_| error_model_input(format!("reading {location} failed")))?;
    // Conditional block: an overlong line - Purpose: Refuse it
    if count as u64 > MAXIMUM_LINE_BYTES { return Err(error_model_input(format!("{location} has a line longer than the limit"))); }
    // Report whether anything was read - Purpose: Zero means the end
    Ok(count > 0)
}

// Allow comparing - Purpose: Name the state of the record reader
#[derive(PartialEq)]
// Define the enumeration called CsvState - Purpose: Where inside a record the reader stands
enum CsvState { FieldStart, Plain, Quoted, QuoteSeen }

// Define the structure called CsvReader - Purpose: Read records one at a time and count lines
struct CsvReader<'a> {
    // Field holding the stream - Purpose: The bytes
    stream: Box<dyn BufRead>,
    // Field holding the location - Purpose: For messages
    location: &'a str,
    // Field holding the line number - Purpose: For messages
    line: usize,
    // Field holding the line buffer - Purpose: Reused
    buffer: Vec<u8>,
}

// Implement the record reader - Purpose: The standard quoting rules
impl CsvReader<'_> {
    // Define a function called table_reader_fail with a reason - Purpose: Build an error naming the line and no value
    fn table_reader_fail(&self, reason: &str) -> crate::error_model::DiffError { error_model_input(format!("{} line {}: {reason}", self.location, self.line)) }

    // Define a function called table_reader_next_record - Purpose: Return the fields and whether the line was blank, or nothing at the end
    fn table_reader_next_record(&mut self) -> Outcome<Option<(Vec<String>, bool)>> {
        // Start the record - Purpose: No fields yet
        let (mut fields, mut field, mut state): (Vec<Vec<u8>>, Vec<u8>, CsvState) = (Vec::new(), Vec::new(), CsvState::FieldStart);
        // Remember the size of the record - Purpose: Bound multi line records
        let mut record_bytes = 0u64;
        // Loop block: read lines until the record ends - Purpose: Quoted fields may span lines
        loop {
            // Conditional block: the end of the file - Purpose: Close what is open
            if !table_reader_line(self.stream.as_mut(), &mut self.buffer, self.location)? {
                // Conditional block: an open quote - Purpose: The file is cut off
                if state == CsvState::Quoted { return Err(self.table_reader_fail("a quoted field never ends")); }
                // Conditional block: nothing was read - Purpose: No more records
                if fields.is_empty() && field.is_empty() && state == CsvState::FieldStart { return Ok(None); }
                // Leave the loop - Purpose: The last line had no line end
                break;
            }
            // Count the line - Purpose: For messages
            self.line += 1;
            // Add to the record size - Purpose: Bound it
            record_bytes += self.buffer.len() as u64;
            // Conditional block: an overlong record - Purpose: Refuse it
            if record_bytes > MAXIMUM_LINE_BYTES { return Err(self.table_reader_fail("the record is longer than the limit")); }
            // Conditional block: a blank line outside quotes - Purpose: The caller decides what it means
            if state == CsvState::FieldStart && fields.is_empty() && matches!(self.buffer.as_slice(), b"\n" | b"\r\n") { return Ok(Some((vec![String::new()], true))); }
            // Loop block: consume each byte - Purpose: Apply the quoting rules
            for &byte in &self.buffer {
                // Choose by state and byte - Purpose: One rule per case
                match (&state, byte) {
                    // Arm for an opening quote - Purpose: Start a quoted field
                    (CsvState::FieldStart, b'"') => state = CsvState::Quoted,
                    // Arm for the second quote of a pair - Purpose: A literal quote
                    (CsvState::QuoteSeen, b'"') => { field.push(b'"'); state = CsvState::Quoted; }
                    // Arm for a quote inside a quoted field - Purpose: It may end the field
                    (CsvState::Quoted, b'"') => state = CsvState::QuoteSeen,
                    // Arm for other quoted bytes - Purpose: Keep them, line ends included
                    (CsvState::Quoted, other) => field.push(other),
                    // Arm for a separator - Purpose: Close the field
                    (_, b',') => { fields.push(std::mem::take(&mut field)); state = CsvState::FieldStart; }
                    // Arm for a line end - Purpose: Drop the carriage return of a plain field
                    (_, b'\n') => { if state != CsvState::QuoteSeen && field.last() == Some(&b'\r') { field.pop(); } }
                    // Arm for a carriage return after a closing quote - Purpose: Part of the line end
                    (CsvState::QuoteSeen, b'\r') => {}
                    // Arm for text after a closing quote - Purpose: Refuse a malformed field
                    (CsvState::QuoteSeen, _) => return Err(self.table_reader_fail("text follows a closing quote")),
                    // Arm for plain bytes - Purpose: Collect them
                    (_, other) => { field.push(other); state = CsvState::Plain; }
                }
            }
            // Conditional block: the record ended with this line - Purpose: Only quoted fields continue
            if state != CsvState::Quoted { break; }
        }
        // Close the last field - Purpose: It has no separator after it
        fields.push(field);
        // Conditional block: too many columns - Purpose: Bound memory use
        if fields.len() > MAXIMUM_COLUMNS { return Err(self.table_reader_fail("too many columns")); }
        // Conditional block: an oversize value - Purpose: Bound memory use
        if fields.iter().any(|value| value.len() > MAXIMUM_VALUE_BYTES) { return Err(self.table_reader_fail("a value is longer than the limit")); }
        // Convert to text - Purpose: Only valid text is accepted
        let texts = fields.into_iter().map(String::from_utf8).collect::<Result<Vec<_>, _>>().map_err(|_| self.table_reader_fail("the text is not valid UTF-8"))?;
        // Return the record - Purpose: Hand it to the caller
        Ok(Some((texts, false)))
    }
}

// Define a function called table_reader_csv with a stream and settings - Purpose: Read a whole CSV table
fn table_reader_csv(stream: Box<dyn BufRead>, location: &str, maximum_rows: usize, null_values: &[String]) -> Outcome<Table> {
    // Create the record reader - Purpose: Start at line zero
    let mut reader = CsvReader { stream, location, line: 0, buffer: Vec::new() };
    // Find the header - Purpose: Skip blank lines before it
    let mut header = loop {
        // Conditional block: choose by what was read - Purpose: A header is required
        match reader.table_reader_next_record()? {
            // Arm for a blank line - Purpose: Skip it
            Some((_, true)) => continue,
            // Arm for the header - Purpose: Use it
            Some((fields, false)) => break fields,
            // Arm for an empty file - Purpose: Nothing to compare
            None => return Err(error_model_input(format!("{location} is empty; a header row is required"))),
        }
    };
    // Strip a byte order mark - Purpose: Some programs write one
    if let Some(stripped) = header[0].strip_prefix('\u{feff}') { header[0] = stripped.to_string(); }
    // Create the name set - Purpose: Find repeats
    let mut seen = HashSet::new();
    // Conditional block: empty or repeated names - Purpose: Columns must be nameable
    if header.iter().any(|name| name.is_empty() || !seen.insert(name.clone())) { return Err(error_model_schema(format!("{location} has an empty or repeated column name"))); }
    // Create the table - Purpose: One column per name
    let mut table = Table { columns: header.into_iter().map(|name| Column { name, ..Column::default() }).collect(), rows: 0 };
    // Loop block: read each record - Purpose: Fill the columns
    while let Some((mut fields, blank)) = reader.table_reader_next_record()? {
        // Conditional block: a blank line in a wide table - Purpose: It holds no row
        if blank && table.columns.len() > 1 { continue; }
        // Conditional block: a wrong field count - Purpose: Refuse ragged rows
        if fields.len() != table.columns.len() { return Err(reader.table_reader_fail("the number of fields differs from the header")); }
        // Conditional block: too many rows - Purpose: Bound memory use
        if table.rows == maximum_rows { return Err(reader.table_reader_fail("the row limit is exceeded")); }
        // Loop block: add each field - Purpose: Declared null texts become null
        for (column, value) in table.columns.iter_mut().zip(fields.drain(..)) { column.column_push((!null_values.contains(&value)).then_some(value.as_str())); }
        // Count the row - Purpose: Keep the total
        table.rows += 1;
    }
    // Return the table - Purpose: Hand it to the caller
    Ok(table)
}

// Define a function called table_reader_json_lines with a stream and settings - Purpose: Read a whole JSON Lines table
fn table_reader_json_lines(mut stream: Box<dyn BufRead>, location: &str, maximum_rows: usize, null_values: &[String]) -> Outcome<Table> {
    // Create the table and helpers - Purpose: Columns appear as keys appear
    let (mut table, mut positions, mut buffer, mut line): (Table, HashMap<String, usize>, Vec<u8>, usize) = Default::default();
    // Loop block: read each line - Purpose: One object per line
    while table_reader_line(stream.as_mut(), &mut buffer, location)? {
        // Count the line - Purpose: For messages
        line += 1;
        // Trim the bytes - Purpose: Ignore surrounding space and a byte order mark
        let text = buffer.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&buffer).trim_ascii();
        // Conditional block: a blank line - Purpose: Skip it
        if text.is_empty() { continue; }
        // Parse the line - Purpose: Never echo its content
        let parsed = strict_json_parse(text).map_err(|failure| match failure {
            // Arm for a repeated key - Purpose: Name the line only, because a nested key can be data
            StrictFailure::RepeatedKey(_) => error_model_schema(format!("{location} line {line} repeats a key inside one object")),
            // Arm for broken text - Purpose: Name the line only
            StrictFailure::NotJson => error_model_input(format!("{location} line {line} is not valid JSON")),
        })?;
        // Require an object - Purpose: Keys are the column names
        let serde_json::Value::Object(members) = parsed else { return Err(error_model_input(format!("{location} line {line} is not a JSON object"))); };
        // Conditional block: too many rows - Purpose: Bound memory use
        if table.rows == maximum_rows { return Err(error_model_input(format!("{location} exceeds the row limit"))); }
        // Loop block: add new columns - Purpose: Earlier rows are null in them
        for name in members.keys() {
            // Conditional block: a name not seen before - Purpose: Create and backfill the column
            if !positions.contains_key(name) {
                // Conditional block: too many columns - Purpose: Bound memory use
                if table.columns.len() == MAXIMUM_COLUMNS { return Err(error_model_input(format!("{location} has too many columns"))); }
                // Create the column - Purpose: Filled with nulls so far
                let mut column = Column { name: name.clone(), ..Column::default() };
                // Backfill - Purpose: One null per earlier row
                (0..table.rows).for_each(|_| column.column_push(None));
                // Remember its place - Purpose: Find it again
                positions.insert(name.clone(), table.columns.len());
                // Add it - Purpose: Keep first appearance order
                table.columns.push(column);
            }
        }
        // Loop block: add this row to every column - Purpose: A missing field is null
        for column in &mut table.columns {
            // Turn the member into text - Purpose: Compare by the written form
            let value = match members.get(&column.name) {
                // Arm for missing or null - Purpose: A null
                None | Some(serde_json::Value::Null) => None,
                // Arm for text - Purpose: Use it as it is
                Some(serde_json::Value::String(text)) => Some(text.clone()),
                // Arm for numbers, booleans, lists and objects - Purpose: Use the compact written form
                Some(other) => Some(other.to_string()),
            };
            // Conditional block: an oversize value - Purpose: Bound memory use
            if value.as_ref().is_some_and(|text| text.len() > MAXIMUM_VALUE_BYTES) { return Err(error_model_input(format!("{location} line {line} has a value longer than the limit"))); }
            // Add the value - Purpose: Declared null texts become null
            column.column_push(value.as_deref().filter(|text| !null_values.iter().any(|null| null == text)));
        }
        // Count the row - Purpose: Keep the total
        table.rows += 1;
    }
    // Conditional block: no rows at all - Purpose: An empty file has no columns to compare
    if table.rows == 0 { return Err(error_model_input(format!("{location} holds no rows"))); }
    // Return the table - Purpose: Hand it to the caller
    Ok(table)
}

// Define a function called table_reader_read_table with storage, location, limits and null values - Purpose: Choose the reader by the file ending
pub fn table_reader_read_table(storage: &dyn StorageAdapter, location: &str, limits: Limits, null_values: &[String]) -> Outcome<Table> {
    // Lower the name - Purpose: Endings are not case sensitive
    let name = location.to_ascii_lowercase();
    // Note the format - Purpose: CSV or JSON Lines
    let is_csv = name.ends_with(".csv");
    // Conditional block: an unknown ending - Purpose: Never guess a format
    if !is_csv && !name.ends_with(".jsonl") && !name.ends_with(".ndjson") { return Err(error_model_configuration(format!("{location} must end with .csv, .jsonl, or .ndjson"))); }
    // Open the stream - Purpose: Through the adapter with the limit
    let stream = storage.storage_adapter_open(location, limits.maximum_input_bytes)?;
    // Read by format - Purpose: Hand back the table
    if is_csv { table_reader_csv(stream, location, limits.maximum_rows, null_values) } else { table_reader_json_lines(stream, location, limits.maximum_rows, null_values) }
}
