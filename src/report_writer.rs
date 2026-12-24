// Import the derive trait - Purpose: Write the report as JSON
use serde::Serialize;

// Allow writing - Purpose: One thing that was lost
#[derive(Debug, Default, Serialize)]
// Define the structure called Finding - Purpose: Names and counts only, never values
pub struct Finding {
    // Field holding the code - Purpose: Stable word for scripts
    pub code: &'static str,
    // Field holding the table - Purpose: Where
    pub table: Option<String>,
    // Field holding the column - Purpose: Where
    pub column: Option<String>,
    // Field holding the key domain - Purpose: Which kind of key
    pub domain: Option<String>,
    // Field holding the measured change - Purpose: Null when unbounded or not a ratio
    pub observed: Option<f64>,
    // Field holding the tolerance - Purpose: What was declared
    pub allowed: Option<f64>,
    // Field holding a count - Purpose: How many keys or rows
    pub count: Option<u64>,
    // Field holding the sentence - Purpose: For people
    pub message: String,
}

// Allow writing - Purpose: One column on both sides
#[derive(Debug, Serialize)]
// Define the structure called ColumnReport - Purpose: Counts and kinds
pub struct ColumnReport {
    // Field holding the name - Purpose: Which column
    pub name: String,
    // Field holding the original distinct count - Purpose: Before
    pub original_distinct: u64,
    // Field holding the masked distinct count - Purpose: Null when removed
    pub masked_distinct: Option<u64>,
    // Field holding the original nulls - Purpose: Before
    pub original_null_count: u64,
    // Field holding the masked nulls - Purpose: After
    pub masked_null_count: Option<u64>,
    // Field holding the original kind - Purpose: Before
    pub original_kind: &'static str,
    // Field holding the masked kind - Purpose: After
    pub masked_kind: Option<&'static str>,
}

// Allow writing - Purpose: One table on both sides
#[derive(Debug, Serialize)]
// Define the structure called TableReport - Purpose: Rows and columns
pub struct TableReport {
    // Field holding the name - Purpose: Which table
    pub name: String,
    // Field holding the original rows - Purpose: Before
    pub original_rows: u64,
    // Field holding the masked rows - Purpose: After
    pub masked_rows: u64,
    // Field holding the pairing - Purpose: How rows were matched
    pub row_pairing: &'static str,
    // Field holding the columns - Purpose: Per column counts
    pub columns: Vec<ColumnReport>,
}

// Allow writing - Purpose: One parent and child relation
#[derive(Debug, Serialize)]
// Define the structure called RelationReport - Purpose: Orphans and join rows
pub struct RelationReport {
    // Field holding the child table - Purpose: Which relation
    pub child_table: String,
    // Field holding the child column - Purpose: Which relation
    pub child_column: String,
    // Field holding orphans before - Purpose: Already broken links
    pub original_orphan_rows: u64,
    // Field holding orphans after - Purpose: Broken links now
    pub masked_orphan_rows: u64,
    // Field holding the new orphans - Purpose: Broken by the masking
    pub new_orphan_rows: u64,
    // Field holding join rows before - Purpose: What a join yielded
    pub original_join_rows: u64,
    // Field holding join rows after - Purpose: What it yields now
    pub masked_join_rows: u64,
}

// Allow writing - Purpose: One key domain
#[derive(Debug, Serialize)]
// Define the structure called DomainReport - Purpose: Mapping counts
pub struct DomainReport {
    // Field holding the name - Purpose: Which domain
    pub name: String,
    // Field holding distinct keys before - Purpose: Across member columns
    pub original_distinct_keys: u64,
    // Field holding distinct keys after - Purpose: Across member columns
    pub masked_distinct_keys: u64,
    // Field holding split keys - Purpose: One key became several
    pub split_keys: u64,
    // Field holding collided keys - Purpose: Several keys became one
    pub collided_keys: u64,
    // Field holding null changes - Purpose: Key appeared or vanished
    pub null_changes: u64,
    // Field holding the relations - Purpose: Per child
    pub relations: Vec<RelationReport>,
}

// Allow writing - Purpose: The report of check and summary
#[derive(Debug, Serialize)]
// Define the structure called Report - Purpose: The whole answer
pub struct Report {
    // Field holding the tool name - Purpose: Identify the writer
    pub tool: &'static str,
    // Field holding the version - Purpose: Identify the writer
    pub version: &'static str,
    // Field holding the command - Purpose: check or summary
    pub command: &'static str,
    // Field holding the verdict - Purpose: One word answer
    pub verdict: &'static str,
    // Field holding the findings - Purpose: What was lost
    pub findings: Vec<Finding>,
    // Field holding the tables - Purpose: The counts
    pub tables: Vec<TableReport>,
    // Field holding the domains - Purpose: The key counts
    pub key_domains: Vec<DomainReport>,
    // Field holding the notes - Purpose: Things worth knowing that are not findings
    pub notes: Vec<String>,
}

// Allow writing - Purpose: The report of orphans
#[derive(Debug, Serialize)]
// Define the structure called OrphansReport - Purpose: The orphan counts
pub struct OrphansReport {
    // Field holding the tool name - Purpose: Identify the writer
    pub tool: &'static str,
    // Field holding the version - Purpose: Identify the writer
    pub version: &'static str,
    // Field holding the command - Purpose: orphans
    pub command: &'static str,
    // Field holding the verdict - Purpose: One word answer
    pub verdict: &'static str,
    // Field holding the findings - Purpose: At most one
    pub findings: Vec<Finding>,
    // Field holding the child row count - Purpose: Context
    pub child_rows: u64,
    // Field holding the orphan rows - Purpose: The answer
    pub orphan_rows: u64,
    // Field holding the distinct orphan values - Purpose: How many keys are broken
    pub orphan_values: u64,
}

// Define the enumeration called Answer - Purpose: Either kind of report
pub enum Answer { Full(Report), Orphans(OrphansReport) }

// Implement the helpers - Purpose: Findings decide the exit code
impl Answer {
    // Define a function called report_writer_findings - Purpose: Read the findings of either report
    pub fn report_writer_findings(&self) -> &[Finding] { match self { Answer::Full(report) => &report.findings, Answer::Orphans(report) => &report.findings } }
}

// Define a function called report_writer_clean with text - Purpose: Names with control characters cannot forge lines
fn report_writer_clean(text: &str) -> String { text.chars().map(|character| if character.is_control() { '?' } else { character }).collect() }

// Define a function called report_writer_render with an answer and the format - Purpose: Produce the output text
pub fn report_writer_render(answer: &Answer, as_text: bool) -> String {
    // Conditional block: JSON output - Purpose: The machine form
    if !as_text {
        // Serialize the report - Purpose: These structures always serialize
        let json = match answer { Answer::Full(report) => serde_json::to_string_pretty(report), Answer::Orphans(report) => serde_json::to_string_pretty(report) };
        // Return the JSON with a final line end - Purpose: Friendly to terminals
        return format!("{}\n", json.unwrap_or_default());
    }
    // Start the text - Purpose: Command, verdict and count
    let (command, verdict) = match answer { Answer::Full(report) => (report.command, report.verdict), Answer::Orphans(report) => (report.command, report.verdict) };
    // Write the first line - Purpose: The answer at a glance
    let mut text = format!("deidentification_utility_diff {command}: {verdict} ({} findings)\n", answer.report_writer_findings().len());
    // Loop block: one line per finding - Purpose: Code, place and sentence
    for finding in answer.report_writer_findings() { text.push_str(&format!("{}: {}\n", finding.code, report_writer_clean(&finding.message))); }
    // Conditional block: add counts by report kind - Purpose: The numbers behind the answer
    match answer {
        // Arm for the full report - Purpose: Tables, columns, domains and notes
        Answer::Full(report) => {
            // Loop block: each table - Purpose: Row and column counts
            for table in &report.tables {
                // Write the table line - Purpose: Rows on both sides
                text.push_str(&format!("table {}: rows {} to {}, pairing {}\n", table.name, table.original_rows, table.masked_rows, table.row_pairing));
                // Loop block: each column - Purpose: Counts on both sides
                for column in &table.columns {
                    // Write the masked side - Purpose: A removed column has none
                    let masked = column.masked_distinct.map_or("removed".to_string(), |distinct| format!("distinct {distinct}, nulls {}, kind {}", column.masked_null_count.unwrap_or(0), column.masked_kind.unwrap_or("empty")));
                    // Write the line - Purpose: Before and after
                    text.push_str(&format!("column {}.{}: distinct {}, nulls {}, kind {} to {masked}\n", table.name, report_writer_clean(&column.name), column.original_distinct, column.original_null_count, column.original_kind));
                }
            }
            // Loop block: each domain - Purpose: Mapping and relation counts
            for domain in &report.key_domains {
                // Write the domain line - Purpose: Split and collided keys
                text.push_str(&format!("key domain {}: split {}, collided {}, null changes {}\n", report_writer_clean(&domain.name), domain.split_keys, domain.collided_keys, domain.null_changes));
                // Loop block: each relation - Purpose: Orphans and join rows
                for relation in &domain.relations { text.push_str(&format!("relation {}.{}: new orphan rows {}, join rows {} to {}\n", relation.child_table, report_writer_clean(&relation.child_column), relation.new_orphan_rows, relation.original_join_rows, relation.masked_join_rows)); }
            }
            // Loop block: each note - Purpose: Show them last
            for note in &report.notes { text.push_str(&format!("note: {}\n", report_writer_clean(note))); }
        }
        // Arm for orphans - Purpose: Three counts
        Answer::Orphans(report) => text.push_str(&format!("child rows {}, orphan rows {}, orphan values {}\n", report.child_rows, report.orphan_rows, report.orphan_values)),
    }
    // Return the text - Purpose: Hand it to the command line
    text
}
