// Import the shared helpers - Purpose: Same runner as the other tests
mod common;
// Import everything from the helpers - Purpose: Short test bodies
use common::*;
// Import the error model - Purpose: The mock returns real error kinds
use deidentification_utility_diff::error_model::{error_model_location, Outcome};
// Import the storage trait - Purpose: The collaborator being mocked
use deidentification_utility_diff::storage_adapter::StorageAdapter;
// Import interior mutability - Purpose: The mock records calls
use std::cell::RefCell;
// Import the map type - Purpose: Hold the fake files
use std::collections::BTreeMap;

// Define the structure called MockStorage - Purpose: A stand-in that records every call
#[derive(Default)]
// Define its fields - Purpose: Fake files, calls and writes
struct MockStorage {
    // Field holding the files - Purpose: Location to content
    files: BTreeMap<String, String>,
    // Field holding the calls - Purpose: What was asked, in order
    calls: RefCell<Vec<String>>,
    // Field holding a write failure switch - Purpose: Simulate a refused write
    refuse_writes: bool,
}

// Implement the trait for the mock - Purpose: Replace real storage
impl StorageAdapter for MockStorage {
    // Define opening - Purpose: Record and serve from memory
    fn storage_adapter_open(&self, location: &str, maximum_bytes: u64) -> Outcome<Box<dyn std::io::BufRead>> {
        // Record the call - Purpose: Tests inspect it
        self.calls.borrow_mut().push(format!("open {location} {maximum_bytes}"));
        // Find the file - Purpose: Unknown names fail
        let content = self.files.get(location).ok_or_else(|| error_model_location("no such mock file"))?;
        // Return the stream - Purpose: From memory
        Ok(Box::new(std::io::Cursor::new(content.clone().into_bytes())))
    }
    // Define writing - Purpose: Record and maybe refuse
    fn storage_adapter_write_bytes(&self, location: &str, _bytes: &[u8]) -> Outcome<()> {
        // Record the call - Purpose: Tests inspect it
        self.calls.borrow_mut().push(format!("write {location}"));
        // Answer - Purpose: Failure when switched on
        if self.refuse_writes { Err(error_model_location("write refused")) } else { Ok(()) }
    }
}

// Define a function called mock_new - Purpose: A mock with two good tables
fn mock_new() -> MockStorage {
    // Build the mock - Purpose: Same content on both sides
    let mut mock = MockStorage::default();
    // Add the files - Purpose: Two synthetic tables
    for name in ["s3://b/a.csv", "gs://b/b.csv"] { mock.files.insert(name.to_string(), "a\n1\n".to_string()); }
    // Return it - Purpose: Hand it to the test
    mock
}

// Mark a test - Purpose: Every read goes through the adapter with the limit
#[test]
// Define the test - Purpose: Any location form is passed through unchanged
fn reads_go_through_the_adapter() {
    // Make the mock - Purpose: Two files
    let mock = mock_new();
    // Run - Purpose: Cloud style names
    let (code, _, errors) = run_with(&mock, &["summary", "--original", "s3://b/a.csv", "--masked", "gs://b/b.csv", "--maximum_input_bytes", "77"]);
    // Check success - Purpose: Served from the mock
    assert_eq!(code, 0, "{errors}");
    // Check the calls - Purpose: Both opened with the limit
    assert_eq!(*mock.calls.borrow(), ["open s3://b/a.csv 77", "open gs://b/b.csv 77"]);
}

// Mark a test - Purpose: Bad options stop before any reading
#[test]
// Define the test - Purpose: No call is made for a configuration error
fn configuration_error_reads_nothing() {
    // Make the mock - Purpose: Two files
    let mock = mock_new();
    // Run - Purpose: Output over an input
    let (code, _, _) = run_with(&mock, &["summary", "--original", "s3://b/a.csv", "--masked", "gs://b/b.csv", "--output_file", "gs://b/b.csv"]);
    // Check - Purpose: Exit two and silence
    assert!(code == 2 && mock.calls.borrow().is_empty());
}

// Mark a test - Purpose: A refused write is reported
#[test]
// Define the test - Purpose: Exit three when the report cannot be saved
fn refused_write_exits_three() {
    // Make the mock - Purpose: Refuse writes
    let mock = MockStorage { refuse_writes: true, ..mock_new() };
    // Run - Purpose: Ask for an output file
    let (code, _, errors) = run_with(&mock, &["summary", "--original", "s3://b/a.csv", "--masked", "gs://b/b.csv", "--output_file", "abfss://c@a.dfs.core.windows.net/r.json"]);
    // Check - Purpose: Exit three with the message
    assert!(code == 3 && errors.contains("write refused") && mock.calls.borrow().last().unwrap().starts_with("write abfss://"), "{errors}");
}
