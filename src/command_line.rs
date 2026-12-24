// Import the commands - Purpose: One function per command
use crate::comparison::{comparison_run_check, comparison_run_orphans, comparison_run_summary, CheckRequest, OrphansRequest};
// Import the error helpers - Purpose: Map failures to exit codes
use crate::error_model::{error_model_code, error_model_configuration, error_model_exit_code, error_model_location, DiffError, Outcome};
// Import the writer - Purpose: Render the answer
use crate::report_writer::{report_writer_render, Answer};
// Import the storage trait - Purpose: All reading and writing goes through it
use crate::storage_adapter::StorageAdapter;
// Import the limits - Purpose: Sizes from the options
use crate::table_reader::Limits;
// Import the option parser - Purpose: Declare the command line
use clap::{Args, Parser, Subcommand, ValueEnum};
// Import the writer trait - Purpose: Output goes to any stream
use std::io::Write;

// Allow parsing and copying - Purpose: The two report formats
#[derive(Clone, Copy, ValueEnum)]
// Define the enumeration called OutputFormat - Purpose: JSON or text
enum OutputFormat { Json, Text }

// Allow parsing - Purpose: Options shared by every command
#[derive(Args)]
// Define the structure called CommonOptions - Purpose: Output and limits
struct CommonOptions {
    // Declare the option - Purpose: JSON by default
    #[arg(long = "output_format", value_enum, default_value = "json")]
    // Field holding the format - Purpose: How to write
    output_format: OutputFormat,
    // Declare the option - Purpose: Write to a file or object instead
    #[arg(long = "output_file")]
    // Field holding the output location - Purpose: Optional
    output_file: Option<String>,
    // Declare the option - Purpose: 256 mebibytes by default
    #[arg(long = "maximum_input_bytes", default_value_t = 256 << 20)]
    // Field holding the byte limit - Purpose: Per data file
    maximum_input_bytes: u64,
    // Declare the option - Purpose: Five million by default
    #[arg(long = "maximum_rows", default_value_t = 5_000_000)]
    // Field holding the row limit - Purpose: Per table
    maximum_rows: usize,
}

// Allow parsing - Purpose: The three commands
#[derive(Subcommand)]
// Define the enumeration called Command - Purpose: check, orphans and summary
enum Command {
    /// Say whether the structure survived masking
    // Variant for check - Purpose: The main command
    #[command(name = "check")]
    // Define the check options - Purpose: Tables, keys and policy
    Check {
        /// Original table as location or name=location; may repeat
        // Declare the option - Purpose: One or more original tables
        #[arg(long, required = true)]
        // Field holding the originals - Purpose: Before
        original: Vec<String>,
        /// Masked table as location or name=location; may repeat
        // Declare the option - Purpose: One or more masked tables
        #[arg(long, required = true)]
        // Field holding the masked tables - Purpose: After
        masked: Vec<String>,
        /// Key map file (JSON)
        // Declare the option - Purpose: The declared keys
        #[arg(long)]
        // Field holding the key map location - Purpose: Required
        keys: String,
        /// Tolerance policy file (JSON)
        // Declare the option - Purpose: The declared tolerances
        #[arg(long)]
        // Field holding the policy location - Purpose: Required
        policy: String,
        // Include the shared options - Purpose: Output and limits
        #[command(flatten)]
        // Field holding the shared options - Purpose: Output and limits
        common: CommonOptions,
    },
    /// Count child rows whose key matches no parent row
    // Variant for orphans - Purpose: A single relation
    #[command(name = "orphans")]
    // Define the orphans options - Purpose: Two tables and a key
    Orphans {
        /// Masked child table
        // Declare the option - Purpose: The rows that point
        #[arg(long)]
        // Field holding the child location - Purpose: Required
        masked: String,
        /// Masked parent table
        // Declare the option - Purpose: The rows pointed at
        #[arg(long)]
        // Field holding the parent location - Purpose: Required
        parent: String,
        /// Key column of the child
        // Declare the option - Purpose: The foreign key
        #[arg(long)]
        // Field holding the key - Purpose: Required
        key: String,
        /// Key column of the parent when its name differs
        // Declare the option - Purpose: Optional
        #[arg(long = "parent_key")]
        // Field holding the parent key - Purpose: Optional
        parent_key: Option<String>,
        /// Orphan rows that are acceptable
        // Declare the option - Purpose: Zero by default
        #[arg(long = "maximum_orphan_rows", default_value_t = 0)]
        // Field holding the limit - Purpose: Tolerance
        maximum_orphan_rows: u64,
        /// Text that means a missing value; may repeat
        // Declare the option - Purpose: Empty text by default
        #[arg(long = "null_value")]
        // Field holding the null texts - Purpose: Optional
        null_value: Vec<String>,
        // Include the shared options - Purpose: Output and limits
        #[command(flatten)]
        // Field holding the shared options - Purpose: Output and limits
        common: CommonOptions,
    },
    /// Show counts for both sides without judging
    // Variant for summary - Purpose: A look before writing a policy
    #[command(name = "summary")]
    // Define the summary options - Purpose: Both sides
    Summary {
        /// Original table as location or name=location; may repeat
        // Declare the option - Purpose: One or more original tables
        #[arg(long, required = true)]
        // Field holding the originals - Purpose: Before
        original: Vec<String>,
        /// Masked table as location or name=location; may repeat
        // Declare the option - Purpose: One or more masked tables
        #[arg(long, required = true)]
        // Field holding the masked tables - Purpose: After
        masked: Vec<String>,
        // Include the shared options - Purpose: Output and limits
        #[command(flatten)]
        // Field holding the shared options - Purpose: Output and limits
        common: CommonOptions,
    },
}

// Allow parsing - Purpose: The top level command line
#[derive(Parser)]
// Set the program facts - Purpose: Name and version for help
#[command(name = "deidentification_utility_diff", version, about = "Says whether the structure of tables survived de-identification.")]
// Define the structure called CommandLine - Purpose: One command
struct CommandLine {
    // Mark the command - Purpose: One of three
    #[command(subcommand)]
    // Field holding the command - Purpose: What to do
    command: Command,
}

// Define a function called command_line_named with one argument - Purpose: Split name=location, with main as the default name
fn command_line_named(argument: &str) -> (String, String) {
    // Conditional block: choose by shape - Purpose: A name is lowercase letters, digits and underscores
    match argument.split_once('=') {
        // Arm for a named table - Purpose: Use both parts
        Some((name, location)) if !name.is_empty() && name.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_') => (name.to_string(), location.to_string()),
        // Arm for a bare location - Purpose: The table is main
        _ => ("main".to_string(), argument.to_string()),
    }
}

// Define a function called command_line_same_place with two locations - Purpose: Detect one file written two ways
fn command_line_same_place(first: &str, second: &str) -> bool {
    // Compare text, then real paths when both exist - Purpose: Protect inputs from being overwritten
    first == second || matches!((std::fs::canonicalize(first), std::fs::canonicalize(second)), (Ok(left), Ok(right)) if left == right)
}

// Define a function called command_line_guard with the output and inputs - Purpose: Never write over an input
fn command_line_guard(common: &CommonOptions, inputs: &[&str]) -> Outcome<Limits> {
    // Conditional block: the output names an input - Purpose: Refuse it
    if common.output_file.as_deref().is_some_and(|output| inputs.iter().any(|input| command_line_same_place(output, input))) { return Err(error_model_configuration("--output_file must not be one of the input files")); }
    // Return the limits - Purpose: Hand them to the command
    Ok(Limits { maximum_input_bytes: common.maximum_input_bytes, maximum_rows: common.maximum_rows })
}

// Define a function called command_line_dispatch with the command and storage - Purpose: Run one command and return its answer and output options
fn command_line_dispatch(command: Command, storage: &dyn StorageAdapter) -> Outcome<(Answer, CommonOptions)> {
    // Choose by command - Purpose: Three commands
    match command {
        // Arm for check - Purpose: The main command
        Command::Check { original, masked, keys, policy, common } => {
            // Split the names - Purpose: Table name and location
            let (original, masked): (Vec<_>, Vec<_>) = (original.iter().map(|item| command_line_named(item)).collect(), masked.iter().map(|item| command_line_named(item)).collect());
            // List the inputs - Purpose: For the overwrite guard
            let inputs: Vec<&str> = original.iter().chain(&masked).map(|(_, location)| location.as_str()).chain([keys.as_str(), policy.as_str()]).collect();
            // Guard the output - Purpose: And read the limits
            let limits = command_line_guard(&common, &inputs)?;
            // Run the check - Purpose: Return the answer
            Ok((comparison_run_check(storage, &CheckRequest { original: &original, masked: &masked, keys: &keys, policy: &policy }, limits)?, common))
        }
        // Arm for orphans - Purpose: One relation
        Command::Orphans { masked, parent, key, parent_key, maximum_orphan_rows, null_value, common } => {
            // Guard the output - Purpose: And read the limits
            let limits = command_line_guard(&common, &[&masked, &parent])?;
            // Choose the null texts - Purpose: Empty text unless given
            let null_values = if null_value.is_empty() { vec![String::new()] } else { null_value };
            // Build the request - Purpose: The parent key defaults to the child key
            let request = OrphansRequest { child: &masked, parent: &parent, key: &key, parent_key: parent_key.as_deref().unwrap_or(&key), maximum_orphan_rows, null_values: &null_values };
            // Run the count - Purpose: Return the answer
            Ok((comparison_run_orphans(storage, &request, limits)?, common))
        }
        // Arm for summary - Purpose: Counts only
        Command::Summary { original, masked, common } => {
            // Split the names - Purpose: Table name and location
            let (original, masked): (Vec<_>, Vec<_>) = (original.iter().map(|item| command_line_named(item)).collect(), masked.iter().map(|item| command_line_named(item)).collect());
            // List the inputs - Purpose: For the overwrite guard
            let inputs: Vec<&str> = original.iter().chain(&masked).map(|(_, location)| location.as_str()).collect();
            // Guard the output - Purpose: And read the limits
            let limits = command_line_guard(&common, &inputs)?;
            // Run the summary - Purpose: Return the answer
            Ok((comparison_run_summary(storage, &original, &masked, limits)?, common))
        }
    }
}

// Define a function called command_line_error with an error and a stream - Purpose: Write the error as JSON and return its exit code
pub fn command_line_error(error: &DiffError, errors: &mut dyn Write) -> i32 {
    // Build the document - Purpose: Code and message
    let document = serde_json::json!({ "error_code": error_model_code(error.kind), "message": error.message });
    // Write it - Purpose: A closed stream cannot change the exit code
    let _ = writeln!(errors, "{document}");
    // Return the exit code - Purpose: The documented contract
    error_model_exit_code(error.kind)
}

// Define a function called command_line_execute with arguments, storage and streams - Purpose: Run the whole program without touching the process
pub fn command_line_execute(argv: &[String], storage: &dyn StorageAdapter, output: &mut dyn Write, errors: &mut dyn Write) -> i32 {
    // Parse the arguments - Purpose: Help and mistakes are handled here
    let command_line = match CommandLine::try_parse_from(argv) {
        // Arm for success - Purpose: Continue
        Ok(parsed) => parsed,
        // Arm for help and version - Purpose: Print and succeed
        Err(error) if !error.use_stderr() => { let _ = write!(output, "{error}"); return 0; }
        // Arm for a mistake - Purpose: Exit code two
        Err(error) => return command_line_error(&error_model_configuration(error.to_string()), errors),
    };
    // Run the command and write the answer - Purpose: One place handles every failure
    let outcome = command_line_dispatch(command_line.command, storage).and_then(|(answer, common)| {
        // Render the report - Purpose: JSON or text
        let text = report_writer_render(&answer, matches!(common.output_format, OutputFormat::Text));
        // Conditional block: file or stream - Purpose: Write where asked
        match &common.output_file {
            // Arm for a file - Purpose: Through the adapter
            Some(location) => storage.storage_adapter_write_bytes(location, text.as_bytes())?,
            // Arm for the stream - Purpose: Report a broken stream honestly
            None => output.write_all(text.as_bytes()).map_err(|_| error_model_location("the report could not be written"))?,
        }
        // Return the exit code - Purpose: One for findings
        Ok(i32::from(!answer.report_writer_findings().is_empty()))
    });
    // Return the code - Purpose: Errors write their document
    outcome.unwrap_or_else(|error| command_line_error(&error, errors))
}
