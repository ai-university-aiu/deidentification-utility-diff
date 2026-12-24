// Import the path type - Purpose: Walk the case folders
use std::path::Path;

// Mark a test - Purpose: Every case must reproduce byte for byte
#[test]
// Define the test - Purpose: Run the built program on fixed command lines
fn every_conformance_case_matches() {
    // Name the folder - Purpose: Cases use paths relative to it
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("conformance");
    // List the cases - Purpose: In name order
    let mut cases: Vec<_> = std::fs::read_dir(root.join("cases")).expect("conformance/cases must exist").map(|entry| entry.unwrap().path()).collect();
    // Sort them - Purpose: Stable order
    cases.sort();
    // Refuse an empty suite - Purpose: A suite that runs nothing proves nothing
    assert!(cases.len() >= 10, "only {} cases", cases.len());
    // Loop block: run each case - Purpose: Compare code and output
    for case in cases {
        // Define the reader - Purpose: Files of this case
        let read = |name: &str| std::fs::read_to_string(case.join(name)).unwrap_or_else(|_| panic!("{}/{name}", case.display()));
        // Run the program - Purpose: One argument per line
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_deidentification_utility_diff")).args(read("arguments.txt").lines()).current_dir(&root).output().unwrap();
        // Read the expected code - Purpose: The documented exit code
        let expected: i32 = read("expected_exit_code.txt").trim().parse().unwrap();
        // Join both streams - Purpose: Errors are part of the contract
        let text = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
        // Compare - Purpose: Byte for byte
        assert_eq!((output.status.code(), text.as_str()), (Some(expected), read("expected_output.txt").as_str()), "{}", case.display());
    }
}
