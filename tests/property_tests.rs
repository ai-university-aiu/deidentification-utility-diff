// Import the shared helpers - Purpose: Real files
mod common;
// Import everything from the helpers - Purpose: Short test bodies
use common::*;
// Import the property testing pieces - Purpose: Many random tables
use proptest::prelude::*;

// Define the key map for two random tables - Purpose: One relation
const KEYS_TWO: &str = KEYS;

// Define a function called tables with key numbers and a renaming - Purpose: Build a parent and a child table as CSV
fn tables(parents: usize, children: &[usize], rename: &dyn Fn(usize) -> String) -> (String, String) {
    // Build the parent - Purpose: One row per key
    let parent: String = std::iter::once("customer_id\n".to_string()).chain((0..parents).map(|key| format!("{}\n", rename(key)))).collect();
    // Build the child - Purpose: Each row points at a key, with its own row number
    let child: String = std::iter::once("row,customer_id\n".to_string()).chain(children.iter().enumerate().map(|(row, key)| format!("{row},{}\n", rename(key % parents)))).collect();
    // Return both - Purpose: Hand them to the test
    (parent, child)
}

// Define a function called check with the two sides - Purpose: Run the two table check
fn check(folder: &Folder, original: &(String, String), masked: &(String, String)) -> (i32, String) {
    // Write the files - Purpose: Four tables
    let paths: Vec<String> = [("a.csv", &original.0), ("b.csv", &original.1), ("c.csv", &masked.0), ("d.csv", &masked.1)].iter().map(|(name, text)| folder.folder_file(name, text)).collect();
    // Write the configuration - Purpose: Zero tolerances
    let (keys, policy) = (folder.folder_file("keys.json", KEYS_TWO), folder.folder_file("policy.json", POLICY));
    // Run - Purpose: Named tables
    let result = run(&["check", "--original", &format!("customers={}", paths[0]), "--original", &format!("orders={}", paths[1]), "--masked", &format!("customers={}", paths[2]), "--masked", &format!("orders={}", paths[3]), "--keys", &keys, "--policy", &policy]);
    // Return code and output - Purpose: Hand them back
    (result.0, result.1)
}

// Run the properties - Purpose: A small number of cases keeps the run short
proptest! {
    // Configure the run - Purpose: Forty eight cases each
    #![proptest_config(ProptestConfig::with_cases(48))]

    // Mark a property - Purpose: Any one to one renaming passes
    #[test]
    // Define the property - Purpose: Consistent masking never raises a finding
    fn consistent_renaming_always_passes(parents in 1usize..12, children in proptest::collection::vec(0usize..100, 1..40), shift in 1usize..1000) {
        // Build both sides - Purpose: The renaming is one to one
        let (original, masked) = (tables(parents, &children, &|key| format!("K{key}")), tables(parents, &children, &|key| format!("M{}", key * 7 + shift)));
        // Run - Purpose: Check
        let (code, output) = check(&Folder::folder_new(), &original, &masked);
        // Verify - Purpose: Always within tolerance
        prop_assert_eq!(code, 0, "{}", output);
    }

    // Mark a property - Purpose: Merging two keys is always found
    #[test]
    // Define the property - Purpose: No merge passes quietly
    fn merged_keys_are_always_found(parents in 2usize..12, children in proptest::collection::vec(0usize..100, 1..40)) {
        // Build both sides - Purpose: Key one is renamed to key zero
        let (original, masked) = (tables(parents, &children, &|key| format!("K{key}")), tables(parents, &children, &|key| format!("M{}", if key == 1 { 0 } else { key })));
        // Run - Purpose: Check
        let (code, output) = check(&Folder::folder_new(), &original, &masked);
        // Verify - Purpose: A collision is reported
        prop_assert!(code == 1 && output.contains("key_collision"), "{}", output);
    }

    // Mark a property - Purpose: CSV quoting round trip
    #[test]
    // Define the property - Purpose: Any text written with quoting reads back with the same distinct count
    fn quoted_values_round_trip(values in proptest::collection::vec("[a-z\",\n\r ]{1,8}", 1..20)) {
        // Quote every value - Purpose: The standard quoting rule
        let text: String = std::iter::once("v,w\n".to_string()).chain(values.iter().map(|value| format!("\"{}\",1\n", value.replace('"', "\"\"")))).collect();
        // Make a folder - Purpose: Hold the file
        let folder = Folder::folder_new();
        // Write it - Purpose: One file for both sides
        let file = folder.folder_file("v.csv", &text);
        // Run - Purpose: Summary counts
        let (code, output, errors) = run(&["summary", "--original", &file, "--masked", &file]);
        // Verify the exit code - Purpose: Readable
        prop_assert_eq!(code, 0, "{}", errors);
        // Count distinct values - Purpose: Expected answer
        let expected = values.iter().collect::<std::collections::BTreeSet<_>>().len() as u64;
        // Compare - Purpose: Rows and distinct values survive
        let value = report(&output);
        // Verify counts - Purpose: Same numbers
        prop_assert_eq!((value["tables"][0]["original_rows"].as_u64(), value["tables"][0]["columns"][0]["original_distinct"].as_u64()), (Some(values.len() as u64), Some(expected)));
    }

    // Mark a property - Purpose: Random bytes never crash the reader
    #[test]
    // Define the property - Purpose: Every input ends with a documented code
    fn any_bytes_end_with_a_documented_code(text in "\\PC{0,200}", ending in prop_oneof![Just("csv"), Just("jsonl")]) {
        // Make a folder - Purpose: Hold the file
        let folder = Folder::folder_new();
        // Write it - Purpose: Random content
        let file = folder.folder_file(&format!("r.{ending}"), &text);
        // Run - Purpose: Summary
        let code = run(&["summary", "--original", &file, "--masked", &file]).0;
        // Verify - Purpose: Never an internal error
        prop_assert!([0, 2, 3].contains(&code));
    }
}
