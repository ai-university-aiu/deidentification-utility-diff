// Import the column type - Purpose: Profile its values
use crate::table_reader::Column;

// Allow copying, comparing and printing - Purpose: The kind of a column
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// Define the enumeration called Kind - Purpose: Decide which range checks apply
pub enum Kind { Number, Date, Text, Empty }

// Implement the kind name - Purpose: Shown in reports
impl Kind {
    // Define a function called column_profile_kind_name - Purpose: A stable word
    pub fn column_profile_kind_name(self) -> &'static str { match self { Kind::Number => "number", Kind::Date => "date", Kind::Text => "text", Kind::Empty => "empty" } }
}

// Allow copying - Purpose: Counts of one column
#[derive(Debug, Clone, Copy)]
// Define the structure called Profile - Purpose: Everything compared about a column
pub struct Profile {
    // Field holding the distinct count - Purpose: Nulls excluded
    pub distinct: u64,
    // Field holding the null count - Purpose: Missing values
    pub nulls: u64,
    // Field holding the null share - Purpose: Comparable across row counts
    pub null_rate: f64,
    // Field holding the kind - Purpose: Number, date, text or empty
    pub kind: Kind,
    // Field holding the smallest - Purpose: Never printed
    pub minimum: f64,
    // Field holding the largest - Purpose: Never printed
    pub maximum: f64,
}

// Define a function called column_profile_number with text - Purpose: Read a finite number
fn column_profile_number(text: &str) -> Option<f64> { text.parse::<f64>().ok().filter(|number| number.is_finite()) }

// Define a function called column_profile_date with text - Purpose: Read a year-month-day date as a day number
pub fn column_profile_date(text: &str) -> Option<f64> {
    // Conditional block: check the shape - Purpose: Exactly four, two and two digits
    if text.len() != 10 || !text.bytes().enumerate().all(|(place, byte)| if place == 4 || place == 7 { byte == b'-' } else { byte.is_ascii_digit() }) { return None; }
    // Read the three parts - Purpose: The shape makes this safe
    let (year, month, day): (i64, i64, i64) = (text[0..4].parse().ok()?, text[5..7].parse().ok()?, text[8..10].parse().ok()?);
    // Note leap years - Purpose: February changes
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    // Find the month length - Purpose: Refuse impossible days
    let length = match month { 1 | 3 | 5 | 7 | 8 | 10 | 12 => 31, 4 | 6 | 9 | 11 => 30, 2 if leap => 29, 2 => 28, _ => return None };
    // Conditional block: an impossible day - Purpose: Not a date
    if day < 1 || day > length { return None; }
    // Shift the year to start in March - Purpose: Leap days fall at the end
    let shifted = if month <= 2 { year - 1 } else { year };
    // Count days from a fixed origin - Purpose: The standard civil calendar formula
    let days = 365 * shifted + shifted.div_euclid(4) - shifted.div_euclid(100) + shifted.div_euclid(400) + (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    // Return the day number - Purpose: Differences are day counts
    Some(days as f64)
}

// Define a function called column_profile_build with a column - Purpose: Count, classify and bound one column
pub fn column_profile_build(column: &Column) -> Profile {
    // Count the nulls - Purpose: Rows without a value
    let nulls = (column.column_rows() - column.column_present().count()) as u64;
    // Compute the share - Purpose: Zero for an empty table
    let null_rate = if column.column_rows() == 0 { 0.0 } else { nulls as f64 / column.column_rows() as f64 };
    // Choose the kind and values - Purpose: All numbers, else all dates, else text
    let (kind, numbers) = if column.values.is_empty() {
        // Use the empty kind - Purpose: Nothing to classify
        (Kind::Empty, Vec::new())
    // Otherwise try numbers - Purpose: Numbers come before dates
    } else if let Some(numbers) = column.values.iter().map(|value| column_profile_number(value)).collect::<Option<Vec<_>>>() {
        // Use the number kind - Purpose: Every value is a number
        (Kind::Number, numbers)
    // Otherwise try dates - Purpose: Dates have a fixed shape
    } else if let Some(days) = column.values.iter().map(|value| column_profile_date(value)).collect::<Option<Vec<_>>>() {
        // Use the date kind - Purpose: Every value is a date
        (Kind::Date, days)
    // Otherwise it is text - Purpose: No range applies
    } else {
        // Use the text kind - Purpose: No range applies
        (Kind::Text, Vec::new())
    };
    // Find the smallest - Purpose: For the range check
    let minimum = numbers.iter().copied().fold(f64::INFINITY, f64::min);
    // Find the largest - Purpose: For the range check
    let maximum = numbers.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    // Return the profile - Purpose: Hand it to the comparison
    Profile { distinct: column.values.len() as u64, nulls, null_rate, kind, minimum, maximum }
}
