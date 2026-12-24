// Define the kinds of failure - Purpose: Every failure maps to one documented exit code
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// Define the enumeration called ErrorKind - Purpose: Name each way the program can fail
pub enum ErrorKind {
    // Variant for a bad option or setting - Purpose: Exit code two
    Configuration,
    // Variant for a document that breaks its format rules - Purpose: Exit code two
    Schema,
    // Variant for data that cannot be read - Purpose: Exit code three
    Input,
    // Variant for a place that cannot be reached - Purpose: Exit code three
    Location,
    // Variant for a defect in the program - Purpose: Exit code four
    Internal,
}

// Allow copies and printing of the error - Purpose: Tests compare and show errors
#[derive(Debug, Clone, PartialEq, Eq)]
// Define the structure called DiffError - Purpose: Carry a kind and a message that never holds a cell value
pub struct DiffError {
    // Field holding the kind - Purpose: Selects the exit code
    pub kind: ErrorKind,
    // Field holding the message - Purpose: Tell the person what went wrong
    pub message: String,
}

// Define the type called Outcome - Purpose: Shorten every fallible signature
pub type Outcome<T> = Result<T, DiffError>;

// Define a function called error_model_new with a kind and a message - Purpose: Build an error in one step
pub fn error_model_new(kind: ErrorKind, message: impl Into<String>) -> DiffError {
    // Return the error - Purpose: Hand it to the caller
    DiffError { kind, message: message.into() }
}

// Define a function called error_model_configuration with a message - Purpose: Build a configuration error
pub fn error_model_configuration(message: impl Into<String>) -> DiffError {
    // Return the error - Purpose: Hand it to the caller
    error_model_new(ErrorKind::Configuration, message)
}

// Define a function called error_model_schema with a message - Purpose: Build a schema error
pub fn error_model_schema(message: impl Into<String>) -> DiffError {
    // Return the error - Purpose: Hand it to the caller
    error_model_new(ErrorKind::Schema, message)
}

// Define a function called error_model_input with a message - Purpose: Build an unreadable input error
pub fn error_model_input(message: impl Into<String>) -> DiffError {
    // Return the error - Purpose: Hand it to the caller
    error_model_new(ErrorKind::Input, message)
}

// Define a function called error_model_location with a message - Purpose: Build an unreachable location error
pub fn error_model_location(message: impl Into<String>) -> DiffError {
    // Return the error - Purpose: Hand it to the caller
    error_model_new(ErrorKind::Location, message)
}

// Define a function called error_model_exit_code with a kind - Purpose: One place defines the exit codes
pub fn error_model_exit_code(kind: ErrorKind) -> i32 {
    // Choose by kind - Purpose: Follow the documented contract
    match kind {
        // Arm for configuration and schema - Purpose: Both are exit code two
        ErrorKind::Configuration | ErrorKind::Schema => 2,
        // Arm for input and location - Purpose: Both are exit code three
        ErrorKind::Input | ErrorKind::Location => 3,
        // Arm for internal - Purpose: Exit code four
        ErrorKind::Internal => 4,
    }
}

// Define a function called error_model_code with a kind - Purpose: Give the stable text code written in error reports
pub fn error_model_code(kind: ErrorKind) -> &'static str {
    // Choose by kind - Purpose: One text per kind
    match kind {
        // Arm for configuration - Purpose: Stable name
        ErrorKind::Configuration => "configuration_error",
        // Arm for schema - Purpose: Stable name
        ErrorKind::Schema => "schema_error",
        // Arm for input - Purpose: Stable name
        ErrorKind::Input => "input_error",
        // Arm for location - Purpose: Stable name
        ErrorKind::Location => "location_error",
        // Arm for internal - Purpose: Stable name
        ErrorKind::Internal => "internal_error",
    }
}
