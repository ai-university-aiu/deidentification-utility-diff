// Allow unused helpers - Purpose: Each test file uses only some of them
#![allow(dead_code)]
// Import the command line - Purpose: Tests drive the whole program
use deidentification_utility_diff::command_line::command_line_execute;
// Import the adapters - Purpose: Real files by default
use deidentification_utility_diff::storage_adapter::{LocalStorage, StorageAdapter};
// Import the path type - Purpose: Build file names
use std::path::PathBuf;
// Import atomic counter pieces - Purpose: Make unique folder names
use std::sync::atomic::{AtomicUsize, Ordering};

// Define a counter - Purpose: Two tests never share a folder
static FOLDER_NUMBER: AtomicUsize = AtomicUsize::new(0);

// Define the structure called Folder - Purpose: A temporary folder removed at the end of a test
pub struct Folder(pub PathBuf);

// Remove the folder when dropped - Purpose: Leave no files behind
impl Drop for Folder {
    // Define dropping - Purpose: Delete the folder and its files
    fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); }
}

// Define the helpers of the folder - Purpose: Write files and name them
impl Folder {
    // Define a function called folder_new - Purpose: Create a fresh empty folder
    pub fn folder_new() -> Folder {
        // Build a unique name - Purpose: Process number plus counter
        let path = std::env::temp_dir().join(format!("deidentification_utility_diff_{}_{}", std::process::id(), FOLDER_NUMBER.fetch_add(1, Ordering::SeqCst)));
        // Create it - Purpose: Tests write into it
        std::fs::create_dir_all(&path).unwrap();
        // Return the folder - Purpose: Hand it to the test
        Folder(path)
    }
    // Define a function called folder_file with a name and content - Purpose: Write one file and return its path text
    pub fn folder_file(&self, name: &str, content: &str) -> String {
        // Join the path - Purpose: Inside this folder
        let path = self.0.join(name);
        // Write the content - Purpose: Test data is synthetic
        std::fs::write(&path, content).unwrap();
        // Return the text - Purpose: Command arguments are text
        path.to_string_lossy().into_owned()
    }
}

// Define a function called run_with with a storage and arguments - Purpose: Capture the exit code and both streams
pub fn run_with(storage: &dyn StorageAdapter, arguments: &[&str]) -> (i32, String, String) {
    // Build the argument list - Purpose: The first item is the program name
    let argv: Vec<String> = std::iter::once("deidentification_utility_diff").chain(arguments.iter().copied()).map(String::from).collect();
    // Prepare buffers - Purpose: Collect the output
    let (mut output, mut errors) = (Vec::new(), Vec::new());
    // Run the command - Purpose: The same call the program makes
    let code = command_line_execute(&argv, storage, &mut output, &mut errors);
    // Return the results - Purpose: Tests inspect them
    (code, String::from_utf8(output).unwrap(), String::from_utf8(errors).unwrap())
}

// Define a function called run with arguments - Purpose: Run against real files
pub fn run(arguments: &[&str]) -> (i32, String, String) { run_with(&LocalStorage, arguments) }

// Define a function called report with the output text - Purpose: Parse the JSON report
pub fn report(text: &str) -> serde_json::Value { serde_json::from_str(text).unwrap() }

// Define a function called codes with a report - Purpose: List the finding codes in order
pub fn codes(value: &serde_json::Value) -> Vec<String> {
    // Collect the codes - Purpose: Short assertions
    value["findings"].as_array().unwrap().iter().map(|finding| finding["code"].as_str().unwrap().to_string()).collect()
}

// Define the synthetic customers table - Purpose: Parent side of the examples
pub const CUSTOMERS: &str = "customer_id,name,age\nC1,Synthetic Person One,20\nC2,Synthetic Person Two,30\nC3,Synthetic Person Three,40\n";
// Define the synthetic orders table - Purpose: Child side of the examples
pub const ORDERS: &str = "order_id,customer_id,amount\nO1,C1,5\nO2,C1,7\nO3,C2,9\nO4,C3,11\n";
// Define a consistent masking of customers - Purpose: Should pass
pub const CUSTOMERS_MASKED: &str = "customer_id,name,age\nX1,Masked A,20\nX2,Masked B,30\nX3,Masked C,40\n";
// Define a consistent masking of orders - Purpose: Should pass
pub const ORDERS_MASKED: &str = "order_id,customer_id,amount\nO1,X1,5\nO2,X1,7\nO3,X2,9\nO4,X3,11\n";
// Define a broken masking of orders - Purpose: One customer renamed differently in the child table
pub const ORDERS_BROKEN: &str = "order_id,customer_id,amount\nO1,Q7,5\nO2,Q7,7\nO3,X2,9\nO4,X3,11\n";
// Define the key map - Purpose: One key domain across two tables
pub const KEYS: &str = r#"{"schema_version":1,"key_domains":[{"name":"customer","parent":{"table":"customers","column":"customer_id"},"children":[{"table":"orders","column":"customer_id"}]}]}"#;
// Define the empty policy - Purpose: Every tolerance is zero
pub const POLICY: &str = r#"{"schema_version":1}"#;

// Define a function called two_table_run with a folder and the masked texts, key map and policy - Purpose: The common two table check
pub fn two_table_run(folder: &Folder, customers_masked: &str, orders_masked: &str, keys: &str, policy: &str) -> (i32, String, String) {
    // Write the original files - Purpose: Fixed synthetic data
    let (customers, orders) = (folder.folder_file("customers.csv", CUSTOMERS), folder.folder_file("orders.csv", ORDERS));
    // Write the masked files - Purpose: The variation under test
    let (masked_customers, masked_orders) = (folder.folder_file("customers_masked.csv", customers_masked), folder.folder_file("orders_masked.csv", orders_masked));
    // Write the configuration - Purpose: Key map and policy
    let (keys_file, policy_file) = (folder.folder_file("keys.json", keys), folder.folder_file("policy.json", policy));
    // Run the check - Purpose: Two named tables
    run(&["check", "--original", &format!("customers={customers}"), "--original", &format!("orders={orders}"), "--masked", &format!("customers={masked_customers}"), "--masked", &format!("orders={masked_orders}"), "--keys", &keys_file, "--policy", &policy_file])
}

// Define a function called one_table_run with a folder, two tables, key map and policy - Purpose: The common single table check
pub fn one_table_run(folder: &Folder, extension: &str, original: &str, masked: &str, keys: &str, policy: &str) -> (i32, String, String) {
    // Write the data files - Purpose: The given format
    let (original_file, masked_file) = (folder.folder_file(&format!("original.{extension}"), original), folder.folder_file(&format!("masked.{extension}"), masked));
    // Write the configuration - Purpose: Key map and policy
    let (keys_file, policy_file) = (folder.folder_file("keys.json", keys), folder.folder_file("policy.json", policy));
    // Run the check - Purpose: The table is named main
    run(&["check", "--original", &original_file, "--masked", &masked_file, "--keys", &keys_file, "--policy", &policy_file])
}
