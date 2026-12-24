// Import the command line - Purpose: The program only wires the library to the process
use deidentification_utility_diff::command_line::command_line_execute;

// Build this version only with cloud storage - Purpose: Serve all address forms
#[cfg(feature = "cloud_storage")]
// Define a function called main_run with the arguments - Purpose: Use the cloud adapter, which also handles local paths
fn main_run(argv: &[String]) -> i32 {
    // Create the adapter - Purpose: Credentials come from the standard environment variables
    match deidentification_utility_diff::cloud_storage::CloudStorage::cloud_storage_new(Box::new(deidentification_utility_diff::cloud_storage::EnvironmentStoreFactory)) {
        // Arm for success - Purpose: Run with it
        Ok(storage) => command_line_execute(argv, &storage, &mut std::io::stdout(), &mut std::io::stderr()),
        // Arm for failure - Purpose: Report it
        Err(error) => deidentification_utility_diff::command_line::command_line_error(&error, &mut std::io::stderr()),
    }
}

// Build this version without cloud storage - Purpose: The default has no cloud code
#[cfg(not(feature = "cloud_storage"))]
// Define a function called main_run with the arguments - Purpose: Local files only
fn main_run(argv: &[String]) -> i32 {
    // Run with the local adapter - Purpose: No account needed
    command_line_execute(argv, &deidentification_utility_diff::storage_adapter::LocalStorage, &mut std::io::stdout(), &mut std::io::stderr())
}

// Define the main function - Purpose: Run and exit with the documented code
fn main() {
    // Collect the arguments - Purpose: Non text arguments are replaced rather than crashing
    let argv: Vec<String> = std::env::args_os().map(|argument| argument.to_string_lossy().into_owned()).collect();
    // Silence panic text - Purpose: A crash message could carry data
    std::panic::set_hook(Box::new(|_| {}));
    // Run and catch a crash - Purpose: It becomes exit code four
    let code = std::panic::catch_unwind(|| main_run(&argv)).unwrap_or_else(|_| {
        // Say so plainly - Purpose: Without details that could hold data
        eprintln!("{{\"error_code\":\"internal_error\",\"message\":\"the program stopped unexpectedly\"}}");
        // Use exit code four - Purpose: The documented contract
        4
    });
    // Exit with the code - Purpose: Report the result to the shell
    std::process::exit(code);
}
