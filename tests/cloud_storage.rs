// Build these tests only with the cloud feature - Purpose: The default build has no cloud code
#![cfg(feature = "cloud_storage")]
// Import the shared helpers - Purpose: The common runner
mod common;
// Import everything from the helpers - Purpose: Short test bodies
use common::*;
// Import the cloud adapter - Purpose: The code under test
use deidentification_utility_diff::cloud_storage::{CloudStorage, CloudStoreFactory};
// Import the error types - Purpose: Check the kinds
use deidentification_utility_diff::error_model::{ErrorKind, Outcome};
// Import the location types - Purpose: Check parsing
use deidentification_utility_diff::location::{location_parse, LocationPlatform, ParsedLocation};
// Import the storage trait - Purpose: Call the adapter as the core does
use deidentification_utility_diff::storage_adapter::StorageAdapter;
// Import the in memory store - Purpose: A stand-in for every platform
use object_store::{memory::InMemory, ObjectStore};
// Import shared pointers - Purpose: One store shared by all containers
use std::sync::Arc;

// Define the structure called MemoryFactory - Purpose: Hands out the same memory store
struct MemoryFactory(Arc<InMemory>);

// Implement the factory - Purpose: Replace the real platforms
impl CloudStoreFactory for MemoryFactory {
    // Define opening - Purpose: Return the memory store
    fn cloud_storage_open_store(&self, _location: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>> { Ok(self.0.clone()) }
}

// Define a function called adapter - Purpose: A cloud adapter over memory
fn adapter() -> CloudStorage { CloudStorage::cloud_storage_new(Box::new(MemoryFactory(Arc::new(InMemory::new())))).unwrap() }

// Mark a test - Purpose: Address parsing
#[test]
// Define the test - Purpose: Each form splits into its parts and half addresses are refused
fn addresses_are_parsed() {
    // Parse the Azure form - Purpose: Container, account and path
    let azure = location_parse("abfss://box@acct.dfs.core.windows.net/a/b.csv").unwrap();
    // Check the parts - Purpose: All four
    assert_eq!((azure.platform, azure.container.as_str(), azure.account.as_str(), azure.path.as_str()), (LocationPlatform::MicrosoftAzure, "box", "acct", "a/b.csv"));
    // Check the others - Purpose: Google and Amazon
    assert_eq!((location_parse("gs://b/x").unwrap().platform, location_parse("s3://b/x").unwrap().platform, location_parse("dir/x").unwrap().platform), (LocationPlatform::GoogleCloud, LocationPlatform::AmazonWebServices, LocationPlatform::Local));
    // Check refusals - Purpose: Unknown scheme and missing parts
    for bad in ["ftp://b/x", "s3://b", "s3:///x", "abfss://box/x"] { assert!(location_parse(bad).is_err(), "{bad}"); }
}

// Mark a test - Purpose: All three address forms give the same report
#[test]
// Define the test - Purpose: Write then check through the adapter
fn the_three_forms_give_the_same_report() {
    // Make the adapter - Purpose: Memory behind it
    let storage = adapter();
    // Collect the reports - Purpose: Compare them
    let mut reports = Vec::new();
    // Loop block: one round per platform - Purpose: Same data everywhere
    for base in ["gs://bucket", "s3://bucket", "abfss://box@acct.dfs.core.windows.net"] {
        // Write the inputs - Purpose: Through the adapter
        for (name, text) in [("o.csv", "k\nA\nB\n"), ("m.csv", "k\nX\nX\n"), ("k.json", r#"{"schema_version":1,"key_domains":[{"name":"k","parent":{"table":"main","column":"k"}}]}"#), ("p.json", POLICY)] { storage.storage_adapter_write_bytes(&format!("{base}/{name}"), text.as_bytes()).unwrap(); }
        // Run the check - Purpose: With the report written back
        let (code, _, errors) = run_with(&storage, &["check", "--original", &format!("{base}/o.csv"), "--masked", &format!("{base}/m.csv"), "--keys", &format!("{base}/k.json"), "--policy", &format!("{base}/p.json"), "--output_file", &format!("{base}/r.json")]);
        // Check the exit code - Purpose: A merged key
        assert_eq!(code, 1, "{errors}");
        // Read the report back - Purpose: Prove the write
        let mut text = String::new();
        // Read it - Purpose: Through the adapter
        std::io::Read::read_to_string(&mut storage.storage_adapter_open(&format!("{base}/r.json"), 1 << 20).unwrap(), &mut text).unwrap();
        // Keep it - Purpose: Compare later
        reports.push(text);
    }
    // Compare - Purpose: Byte for byte
    assert!(reports[0].contains("key_collision") && reports[0] == reports[1] && reports[1] == reports[2]);
}

// Mark a test - Purpose: Limits and missing objects
#[test]
// Define the test - Purpose: Both give input or location errors, and local paths still work
fn limits_and_missing_objects() {
    // Make the adapter - Purpose: Memory behind it
    let storage = adapter();
    // Store an object - Purpose: Six bytes
    storage.storage_adapter_write_bytes("s3://b/x.csv", b"a\n1\n2\n").unwrap();
    // Too large - Purpose: Refused as input
    assert_eq!(storage.storage_adapter_open("s3://b/x.csv", 3).err().map(|error| error.kind), Some(ErrorKind::Input));
    // Missing - Purpose: A location error without the store's own text
    assert_eq!(storage.storage_adapter_open("s3://b/none.csv", 100).err().map(|error| error.message), Some("cannot read s3://b/none.csv: the object was not found".to_string()));
    // Make a local file - Purpose: The baseline through the same adapter
    let folder = Folder::folder_new();
    // Read it - Purpose: Unchanged behaviour
    assert!(storage.storage_adapter_open(&folder.folder_file("l.csv", "a\n"), 100).is_ok());
}
