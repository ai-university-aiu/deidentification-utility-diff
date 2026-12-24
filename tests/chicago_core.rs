// Import the shared helpers - Purpose: Real parts, real files
mod common;
// Import everything from the helpers - Purpose: Short test bodies
use common::*;

// Define a key map with no domains - Purpose: Column checks alone
const NO_KEYS: &str = r#"{"schema_version":1,"key_domains":[]}"#;

// Mark a test - Purpose: A consistent masking passes
#[test]
// Define the test - Purpose: Exit zero and no findings
fn consistent_masking_passes() {
    // Make a folder - Purpose: Hold the files
    let folder = Folder::folder_new();
    // Run the check - Purpose: Good masking
    let (code, output, errors) = two_table_run(&folder, CUSTOMERS_MASKED, ORDERS_MASKED, KEYS, r#"{"schema_version":1,"columns":{}}"#);
    // Check the result - Purpose: The name column changes values but keeps its structure
    assert_eq!((code, errors.as_str()), (0, ""), "{output}");
    // Check the verdict - Purpose: Stable word
    assert_eq!(report(&output)["verdict"], "within_tolerance");
}

// Mark a test - Purpose: The example of the Definition
#[test]
// Define the test - Purpose: A key renamed differently in two tables is found
fn inconsistent_key_is_found() {
    // Make a folder - Purpose: Hold the files
    let folder = Folder::folder_new();
    // Run the check - Purpose: Broken orders
    let (code, output, _) = two_table_run(&folder, CUSTOMERS_MASKED, ORDERS_BROKEN, KEYS, POLICY);
    // Check the exit code - Purpose: Structure lost
    assert_eq!(code, 1, "{output}");
    // Parse the report - Purpose: Inspect counts
    let value = report(&output);
    // Check the codes - Purpose: Split, orphans and lost join rows
    assert_eq!(codes(&value), ["key_split", "orphans_created", "join_row_count_changed"]);
    // Read the relation - Purpose: Check the numbers
    let relation = &value["key_domains"][0]["relations"][0];
    // Check orphans and join rows - Purpose: Two orders lost their customer
    assert_eq!((relation["new_orphan_rows"].as_u64(), relation["original_join_rows"].as_u64(), relation["masked_join_rows"].as_u64()), (Some(2), Some(4), Some(2)));
}

// Mark a test - Purpose: Two keys merged into one
#[test]
// Define the test - Purpose: A collision and a lower distinct count are found
fn merged_keys_are_a_collision() {
    // Make a folder - Purpose: Hold the files
    let folder = Folder::folder_new();
    // Run with two customers merged - Purpose: C2 and C3 both become X2
    let (code, output, _) = two_table_run(&folder, &CUSTOMERS_MASKED.replace("X3", "X2"), &ORDERS_MASKED.replace("X3", "X2"), KEYS, POLICY);
    // Check the code and the findings - Purpose: Collision appears
    assert!(code == 1 && codes(&report(&output)).contains(&"key_collision".to_string()), "{output}");
}

// Mark a test - Purpose: A key that becomes missing
#[test]
// Define the test - Purpose: A key turned into a null is found
fn key_turned_null_is_found() {
    // Make a folder - Purpose: Hold the files
    let folder = Folder::folder_new();
    // Run with one child key removed - Purpose: Null where a value was
    let (code, output, _) = two_table_run(&folder, CUSTOMERS_MASKED, &ORDERS_MASKED.replace("O4,X3", "O4,"), KEYS, POLICY);
    // Check the findings - Purpose: The null change is named
    assert!(code == 1 && codes(&report(&output)).contains(&"key_null_changed".to_string()), "{output}");
}

// Mark a test - Purpose: Row counts
#[test]
// Define the test - Purpose: A lost row is found and cannot be paired by position
fn lost_row_is_found() {
    // Make a folder - Purpose: Hold the files
    let folder = Folder::folder_new();
    // Run with one order missing - Purpose: Fewer rows
    let (code, output, _) = two_table_run(&folder, CUSTOMERS_MASKED, &ORDERS_MASKED.replace("O4,X3,11\n", ""), KEYS, POLICY);
    // Read the codes - Purpose: Both findings
    let found = codes(&report(&output));
    // Check them - Purpose: Count change and no pairing
    assert!(code == 1 && found.contains(&"row_count_changed".to_string()) && found.contains(&"rows_not_pairable".to_string()) && found.contains(&"key_frequency_changed".to_string()), "{output}");
}

// Mark a test - Purpose: Reordered rows with a pairing column
#[test]
// Define the test - Purpose: A declared pairing column allows any row order
fn pairing_column_allows_reordering() {
    // Make a folder - Purpose: Hold the files
    let folder = Folder::folder_new();
    // Reorder the masked orders - Purpose: Same rows, other order
    let reordered = "order_id,customer_id,amount\nO4,X3,11\nO3,X2,9\nO2,X1,7\nO1,X1,5\n";
    // Declare the pairing column - Purpose: The order number was not masked
    let keys = KEYS.replace("\"schema_version\":1,", "\"schema_version\":1,\"tables\":{\"orders\":{\"row_pairing\":{\"column\":\"order_id\"}}},");
    // Run the check - Purpose: Should pass
    let (code, output, errors) = two_table_run(&folder, CUSTOMERS_MASKED, reordered, &keys, POLICY);
    // Check the result - Purpose: No false finding
    assert_eq!(code, 0, "{output}{errors}");
}

// Mark a test - Purpose: No pairing at all
#[test]
// Define the test - Purpose: Without pairing the counts per key are still compared
fn unpaired_tables_compare_key_frequencies() {
    // Make a folder - Purpose: Hold the files
    let folder = Folder::folder_new();
    // Declare no pairing - Purpose: Rows are in unknown order
    let keys = KEYS.replace("\"schema_version\":1,", "\"schema_version\":1,\"tables\":{\"orders\":{\"row_pairing\":\"none\"}},");
    // Run a good reordered masking - Purpose: Passes
    let (code, output, _) = two_table_run(&folder, CUSTOMERS_MASKED, "order_id,customer_id,amount\nO4,X3,11\nO1,X1,5\nO2,X1,7\nO3,X2,9\n", &keys, POLICY);
    // Check success - Purpose: Order does not matter
    assert_eq!(code, 0, "{output}");
    // Run a bad masking - Purpose: One order moved so the counts per customer change
    let (code, output, _) = two_table_run(&folder, CUSTOMERS_MASKED, "order_id,customer_id,amount\nO1,X1,5\nO2,X1,7\nO3,X1,9\nO4,X3,11\n", &keys, POLICY);
    // Check the finding - Purpose: Frequencies differ
    assert!(code == 1 && codes(&report(&output)).contains(&"key_frequency_changed".to_string()), "{output}");
}

// Mark a test - Purpose: Orphans present before masking are not blamed on it
#[test]
// Define the test - Purpose: Existing orphans kept as they were pass
fn existing_orphans_are_not_new() {
    // Make a folder - Purpose: Hold the files
    let folder = Folder::folder_new();
    // Write tables with one orphan on both sides - Purpose: Z9 has no parent before or after
    let parent = folder.folder_file("parent.csv", "k\nA\n");
    // Write the masked parent - Purpose: Renamed
    let parent_masked = folder.folder_file("parent_masked.csv", "k\nB\n");
    // Write the child - Purpose: One orphan
    let child = folder.folder_file("child.csv", "k\nA\nZ9\n");
    // Write the masked child - Purpose: The orphan is renamed too
    let child_masked = folder.folder_file("child_masked.csv", "k\nB\nW4\n");
    // Write the key map - Purpose: One relation
    let keys = folder.folder_file("keys.json", r#"{"schema_version":1,"key_domains":[{"name":"k","parent":{"table":"parent","column":"k"},"children":[{"table":"child","column":"k"}]}]}"#);
    // Write the policy - Purpose: Zero tolerances
    let policy = folder.folder_file("policy.json", POLICY);
    // Run - Purpose: Pass
    let (code, output, errors) = run(&["check", "--original", &format!("parent={parent}"), "--original", &format!("child={child}"), "--masked", &format!("parent={parent_masked}"), "--masked", &format!("child={child_masked}"), "--keys", &keys, "--policy", &policy]);
    // Check - Purpose: No new orphan
    assert_eq!(code, 0, "{output}{errors}");
}

// Mark a test - Purpose: Column tolerances
#[test]
// Define the test - Purpose: A tolerance allows exactly its limit and nothing more
fn distinct_and_null_tolerances_have_exact_edges() {
    // Make a folder - Purpose: Hold the files
    let folder = Folder::folder_new();
    // Define data - Purpose: Four values become two plus one null
    let (original, masked) = ("a,b\n1,p\n2,q\n3,r\n4,s\n", "a,b\n1,p\n2,p\n3,q\n4,\n");
    // Allow exactly the change - Purpose: Distinct falls by one half, nulls rise by one quarter
    let policy = r#"{"schema_version":1,"columns":{"b":{"maximum_distinct_count_change_ratio":0.5,"maximum_null_rate_change":0.25}}}"#;
    // Run - Purpose: At the limit
    assert_eq!(one_table_run(&folder, "csv", original, masked, NO_KEYS, policy).0, 0);
    // Tighten the limit - Purpose: Just beyond
    let (code, output, _) = one_table_run(&folder, "csv", original, masked, NO_KEYS, &policy.replace("0.5", "0.49").replace("0.25", "0.24"));
    // Check both findings - Purpose: Named per column
    assert_eq!((code, codes(&report(&output))), (1, vec!["distinct_count_changed".to_string(), "null_rate_changed".to_string()]));
}

// Mark a test - Purpose: Ranges of numbers and dates
#[test]
// Define the test - Purpose: A collapsed range is found and a tolerance allows it
fn collapsed_ranges_are_found() {
    // Make a folder - Purpose: Hold the files
    let folder = Folder::folder_new();
    // Define data - Purpose: Numbers and dates squeezed
    let (original, masked) = ("n,d\n0,2000-01-01\n50,2000-01-02\n100,2000-01-11\n", "n,d\n25,2000-01-01\n50,2000-01-02\n100,2000-01-06\n");
    // Run with zero tolerance - Purpose: Both found
    let (code, output, _) = one_table_run(&folder, "csv", original, masked, NO_KEYS, POLICY);
    // Parse - Purpose: Inspect
    let value = report(&output);
    // Check codes - Purpose: Two range findings
    assert_eq!((code, codes(&value)), (1, vec!["range_changed".to_string(), "range_changed".to_string()]));
    // Check the ratios - Purpose: A quarter and a half
    assert_eq!((value["findings"][0]["observed"].as_f64(), value["findings"][1]["observed"].as_f64()), (Some(0.25), Some(0.5)));
    // Allow them - Purpose: Declared tolerance
    assert_eq!(one_table_run(&folder, "csv", original, masked, NO_KEYS, r#"{"schema_version":1,"defaults":{"maximum_range_change_ratio":0.5}}"#).0, 0);
}

// Mark a test - Purpose: A range of zero width
#[test]
// Define the test - Purpose: Any movement of a single value range is unbounded
fn zero_width_range_movement_is_unbounded() {
    // Make a folder - Purpose: Hold the files
    let folder = Folder::folder_new();
    // Run - Purpose: Five becomes six
    let (code, output, _) = one_table_run(&folder, "csv", "n\n5\n5\n", "n\n6\n6\n", NO_KEYS, r#"{"schema_version":1,"defaults":{"maximum_range_change_ratio":1000}}"#);
    // Check - Purpose: Observed is written as null
    assert!(code == 1 && report(&output)["findings"][0]["observed"].is_null(), "{output}");
}

// Mark a test - Purpose: Kind changes, removed and added columns
#[test]
// Define the test - Purpose: Each is reported and each flag allows it
fn kind_removal_and_addition() {
    // Make a folder - Purpose: Hold the files
    let folder = Folder::folder_new();
    // Define data - Purpose: Age becomes bands, note disappears, tag appears
    let (original, masked) = ("age,note\n20,a\n30,b\n", "age,tag\n20-29,x\n30-39,y\n");
    // Run - Purpose: Two findings
    let (code, output, _) = one_table_run(&folder, "csv", original, masked, NO_KEYS, POLICY);
    // Check - Purpose: Codes and the note
    assert_eq!((code, codes(&report(&output)), report(&output)["notes"].as_array().unwrap().len()), (1, vec!["column_kind_changed".to_string(), "column_removed".to_string()], 1));
    // Allow both - Purpose: Declared
    let policy = r#"{"schema_version":1,"columns":{"age":{"allow_kind_change":true},"note":{"allow_removed":true}}}"#;
    // Check success - Purpose: Passes
    assert_eq!(one_table_run(&folder, "csv", original, masked, NO_KEYS, policy).0, 0);
}

// Mark a test - Purpose: The ignore flag
#[test]
// Define the test - Purpose: An ignored column raises nothing
fn ignored_column_is_skipped() {
    // Make a folder - Purpose: Hold the files
    let folder = Folder::folder_new();
    // Run - Purpose: Free text replaced by one word
    assert_eq!(one_table_run(&folder, "csv", "t\na\nb\n", "t\nz\nz\n", NO_KEYS, r#"{"schema_version":1,"columns":{"main.t":{"ignore":true}}}"#).0, 0);
}

// Mark a test - Purpose: JSON Lines input
#[test]
// Define the test - Purpose: Missing fields and JSON null are nulls and numbers keep their text
fn json_lines_are_read() {
    // Make a folder - Purpose: Hold the files
    let folder = Folder::folder_new();
    // Run a good masking - Purpose: Late column appears on the second line
    let (code, output, errors) = one_table_run(&folder, "jsonl", "{\"a\":1}\n\n{\"a\":2,\"b\":\"x\"}\n", "{\"a\":1,\"b\":null}\n{\"a\":2,\"b\":\"y\"}\n", NO_KEYS, POLICY);
    // Check - Purpose: Passes
    assert_eq!(code, 0, "{output}{errors}");
    // Check the null count - Purpose: Backfilled for the first row
    assert_eq!(report(&output)["tables"][0]["columns"][1]["original_null_count"], 1);
}

// Mark a test - Purpose: Quoted CSV fields
#[test]
// Define the test - Purpose: Quotes, commas, line breaks and a byte order mark are read
fn quoted_csv_is_read() {
    // Make a folder - Purpose: Hold the files
    let folder = Folder::folder_new();
    // Define data - Purpose: Hard cases
    let original = "\u{feff}a,b\r\n\"x,1\",\"line\none\"\r\n\"say \"\"hi\"\"\",2\r\n";
    // Run against itself - Purpose: Passes
    let (code, output, errors) = one_table_run(&folder, "csv", original, original, NO_KEYS, POLICY);
    // Check - Purpose: Two rows and the first column named a
    assert!(code == 0 && report(&output)["tables"][0]["original_rows"] == 2 && report(&output)["tables"][0]["columns"][0]["name"] == "a", "{output}{errors}");
}

// Mark a test - Purpose: Single column files keep empty rows
#[test]
// Define the test - Purpose: An empty line in a one column file is a null row
fn single_column_empty_lines_are_rows() {
    // Make a folder - Purpose: Hold the files
    let folder = Folder::folder_new();
    // Run - Purpose: Three rows, one null
    let (_, output, _) = one_table_run(&folder, "csv", "a\n1\n\n2\n", "a\n1\n\n2\n", NO_KEYS, POLICY);
    // Check - Purpose: The null is counted
    assert_eq!((report(&output)["tables"][0]["original_rows"].as_u64(), report(&output)["tables"][0]["columns"][0]["original_null_count"].as_u64()), (Some(3), Some(1)));
}

// Mark a test - Purpose: Declared null values
#[test]
// Define the test - Purpose: The word NULL counts as missing when declared
fn declared_null_values() {
    // Make a folder - Purpose: Hold the files
    let folder = Folder::folder_new();
    // Run - Purpose: NULL and empty mean the same
    assert_eq!(one_table_run(&folder, "csv", "a,b\nNULL,1\nq,2\n", "a,b\n,1\nq,2\n", NO_KEYS, r#"{"schema_version":1,"null_values":["","NULL"]}"#).0, 0);
}

// Mark a test - Purpose: Reports never carry values
#[test]
// Define the test - Purpose: Planted marker values never appear in any output
fn no_cell_value_is_printed() {
    // Make a folder - Purpose: Hold the files
    let folder = Folder::folder_new();
    // Run a failing check in both formats - Purpose: Findings of many kinds
    let original = folder.folder_file("original.csv", "k,v\nMARKERKEY1,MARKERVALUE1\nMARKERKEY2,987654321\n");
    // Write the masked file - Purpose: Merged keys and changed values
    let masked = folder.folder_file("masked.csv", "k,v\nMARKERKEY9,MARKERVALUE9\nMARKERKEY9,MARKERVALUE8\n");
    // Write the key map - Purpose: One domain
    let keys = folder.folder_file("keys.json", r#"{"schema_version":1,"key_domains":[{"name":"k","parent":{"table":"main","column":"k"}}]}"#);
    // Write the policy - Purpose: Zero tolerances
    let policy = folder.folder_file("policy.json", POLICY);
    // Try every command and format - Purpose: None may leak
    for format in ["json", "text"] {
        // Run check - Purpose: Fails
        let check = run(&["check", "--original", &original, "--masked", &masked, "--keys", &keys, "--policy", &policy, "--output_format", format]);
        // Run summary - Purpose: Counts only
        let summary = run(&["summary", "--original", &original, "--masked", &masked, "--output_format", format]);
        // Run orphans - Purpose: Counts only
        let orphans = run(&["orphans", "--masked", &original, "--parent", &masked, "--key", "k", "--output_format", format]);
        // Check the exit codes - Purpose: Findings, success, findings
        assert_eq!((check.0, summary.0, orphans.0), (1, 0, 1));
        // Check for leaks - Purpose: No marker anywhere
        for text in [check.1, check.2, summary.1, summary.2, orphans.1, orphans.2] { assert!(!text.contains("MARKER") && !text.contains("987654321"), "{text}"); }
    }
}

// Mark a test - Purpose: Orphans command
#[test]
// Define the test - Purpose: Orphan rows and values are counted and a limit allows them
fn orphans_command_counts() {
    // Make a folder - Purpose: Hold the files
    let folder = Folder::folder_new();
    // Write the tables - Purpose: Two orphan rows of one value and one null
    let (child, parent) = (folder.folder_file("child.csv", "id,x\nA,1\nB,2\nB,3\n,4\n"), folder.folder_file("parent.csv", "key\nA\n"));
    // Run - Purpose: Different column names
    let (code, output, _) = run(&["orphans", "--masked", &child, "--parent", &parent, "--key", "id", "--parent_key", "key"]);
    // Parse - Purpose: Inspect
    let value = report(&output);
    // Check counts - Purpose: Nulls are not orphans
    assert_eq!((code, value["orphan_rows"].as_u64(), value["orphan_values"].as_u64(), value["child_rows"].as_u64()), (1, Some(2), Some(1), Some(4)));
    // Allow them - Purpose: Limit equals the count
    assert_eq!(run(&["orphans", "--masked", &child, "--parent", &parent, "--key", "id", "--parent_key", "key", "--maximum_orphan_rows", "2"]).0, 0);
}

// Mark a test - Purpose: Configuration and schema errors
#[test]
// Define the test - Purpose: Each bad configuration gives exit two
fn configuration_errors_exit_two() {
    // Make a folder - Purpose: Hold the files
    let folder = Folder::folder_new();
    // Define the bad key maps - Purpose: Repeated key, unknown column, unknown member, empty domain, shared column
    let bad_keys = [r#"{"schema_version":1,"schema_version":1,"key_domains":[]}"#, r#"{"schema_version":1,"key_domains":[{"name":"k","parent":{"table":"main","column":"nope"}}]}"#, r#"{"schema_version":1,"key_domains":[],"extra":1}"#, r#"{"schema_version":1,"key_domains":[{"name":"k"}]}"#, r#"{"schema_version":1,"key_domains":[{"name":"k","parent":{"table":"main","column":"a"},"children":[{"table":"main","column":"a"}]}]}"#, r#"{"schema_version":2,"key_domains":[]}"#, "not json"];
    // Try each - Purpose: All exit two
    for keys in bad_keys { assert_eq!(one_table_run(&folder, "csv", "a\n1\n", "a\n1\n", keys, POLICY).0, 2, "{keys}"); }
    // Define the bad policies - Purpose: Negative tolerance, unknown column, unknown field, unknown table
    let bad_policies = [r#"{"schema_version":1,"defaults":{"maximum_null_rate_change":-1}}"#, r#"{"schema_version":1,"columns":{"nope":{}}}"#, r#"{"schema_version":1,"columns":{"a":{"maximum_typo":1}}}"#, r#"{"schema_version":1,"tables":{"nope":{}}}"#, r#"{"schema_version":1,"columns":{"a":{},"a":{}}}"#, r#"{"schema_version":1,"columns":{"a":{},"main.a":{}}}"#];
    // Try each - Purpose: All exit two
    for policy in bad_policies { assert_eq!(one_table_run(&folder, "csv", "a\n1\n", "a\n1\n", NO_KEYS, policy).0, 2, "{policy}"); }
    // Repeated column name - Purpose: Schema error
    assert_eq!(one_table_run(&folder, "csv", "a,a\n1,2\n", "a\n1\n", NO_KEYS, POLICY).0, 2);
    // Repeated key in a data line - Purpose: Schema error that does not echo the key
    let (code, _, errors) = one_table_run(&folder, "jsonl", "{\"a\":{\"MARKER\":1,\"MARKER\":2}}\n", "{\"a\":1}\n", NO_KEYS, POLICY);
    // Check - Purpose: Line number only
    assert!(code == 2 && errors.contains("line 1") && !errors.contains("MARKER"), "{errors}");
    // Unknown ending - Purpose: Format cannot be chosen
    assert_eq!(one_table_run(&folder, "xml", "a\n", "a\n", NO_KEYS, POLICY).0, 2);
    // Unknown option - Purpose: Command line error
    assert_eq!(run(&["check", "--nonsense"]).0, 2);
    // Duplicate and mismatched table names - Purpose: Sides must match
    assert_eq!(run(&["summary", "--original", "a=x.csv", "--masked", "b=y.csv"]).0, 2);
}

// Mark a test - Purpose: Unreadable inputs
#[test]
// Define the test - Purpose: Each unreadable input gives exit three
fn unreadable_inputs_exit_three() {
    // Make a folder - Purpose: Hold the files
    let folder = Folder::folder_new();
    // Try bad data - Purpose: Ragged row, open quote, text after a quote, empty file
    for original in ["a,b\n1\n", "a\n\"open\n", "a\n\"x\"y\n", ""] { assert_eq!(one_table_run(&folder, "csv", original, "a\n1\n", NO_KEYS, POLICY).0, 3, "{original}"); }
    // Try bad JSON lines - Purpose: Not JSON and not an object
    for original in ["{MARKER\n", "[1]\n"] { assert_eq!(one_table_run(&folder, "jsonl", original, "{\"a\":1}\n", NO_KEYS, POLICY).0, 3, "{original}"); }
    // Missing file - Purpose: Exit three
    assert_eq!(run(&["summary", "--original", "/nonexistent/a.csv", "--masked", "/nonexistent/b.csv"]).0, 3);
    // Write two good files - Purpose: Limits
    let file = folder.folder_file("good.csv", "a\n1\n2\n");
    // Byte limit - Purpose: Too large
    assert_eq!(run(&["summary", "--original", &file, "--masked", &file, "--maximum_input_bytes", "3"]).0, 3);
    // Row limit - Purpose: Too many rows
    assert_eq!(run(&["summary", "--original", &file, "--masked", &file, "--maximum_rows", "1"]).0, 3);
    // Cloud address in the default build or without credentials - Purpose: Unreachable
    #[cfg(not(feature = "cloud_storage"))]
    // Check the refusal - Purpose: Exit three
    assert_eq!(run(&["summary", "--original", "s3://bucket/a.csv", "--masked", &file]).0, 3);
}

// Mark a test - Purpose: Output files
#[test]
// Define the test - Purpose: A report can be written to a file but never over an input
fn output_file_is_written_but_never_over_an_input() {
    // Make a folder - Purpose: Hold the files
    let folder = Folder::folder_new();
    // Write an input - Purpose: One row
    let file = folder.folder_file("good.csv", "a\n1\n");
    // Name the output - Purpose: New file
    let target = folder.0.join("report.json").to_string_lossy().into_owned();
    // Run - Purpose: Write the report
    let (code, output, _) = run(&["summary", "--original", &file, "--masked", &file, "--output_file", &target]);
    // Check - Purpose: Nothing on the stream and a report in the file
    assert!(code == 0 && output.is_empty() && std::fs::read_to_string(&target).unwrap().contains("\"summary\""));
    // Refuse overwriting an input - Purpose: Protect the data
    assert_eq!(run(&["summary", "--original", &file, "--masked", &file, "--output_file", &file]).0, 2);
}

// Mark a test - Purpose: Same input, same answer
#[test]
// Define the test - Purpose: Two runs give the same bytes
fn reports_are_deterministic() {
    // Make a folder - Purpose: Hold the files
    let folder = Folder::folder_new();
    // Run twice - Purpose: Same input
    let first = two_table_run(&folder, CUSTOMERS_MASKED, ORDERS_BROKEN, KEYS, POLICY);
    // Compare - Purpose: Byte for byte
    assert_eq!(first, two_table_run(&folder, CUSTOMERS_MASKED, ORDERS_BROKEN, KEYS, POLICY));
}

// Mark a test - Purpose: Schemas match the real documents
#[test]
// Define the test - Purpose: Every report and configuration passes its published schema
fn documents_match_their_schemas() {
    // Make a folder - Purpose: Hold the files
    let folder = Folder::folder_new();
    // Define the loader - Purpose: Read and compile one schema
    let schema = |name: &str| jsonschema::validator_for(&report(&std::fs::read_to_string(format!("{}/schemas/{name}.schema.json", env!("CARGO_MANIFEST_DIR"))).unwrap())).unwrap();
    // Produce a failing report - Purpose: Has findings
    let check = two_table_run(&folder, CUSTOMERS_MASKED, ORDERS_BROKEN, KEYS, POLICY);
    // Name a written file - Purpose: Reuse the inputs
    let file = folder.0.join("orders.csv").to_string_lossy().into_owned();
    // Check the check report - Purpose: Valid
    assert!(schema("check_report").is_valid(&report(&check.1)));
    // Check the summary report - Purpose: Valid
    assert!(schema("summary_report").is_valid(&report(&run(&["summary", "--original", &file, "--masked", &file]).1)));
    // Check the orphans report - Purpose: Valid
    assert!(schema("orphans_report").is_valid(&report(&run(&["orphans", "--masked", &file, "--parent", &file, "--key", "order_id"]).1)));
    // Check the error response - Purpose: Valid
    assert!(schema("error_response").is_valid(&report(&run(&["summary", "--original", "/nonexistent.csv", "--masked", "/nonexistent.csv"]).2)));
    // Check the configuration documents - Purpose: The examples are valid
    assert!(schema("keys_file").is_valid(&report(KEYS)) && schema("policy_file").is_valid(&report(POLICY)));
    // Check a bad document is refused - Purpose: The schema is not empty
    assert!(!schema("policy_file").is_valid(&report(r#"{"schema_version":1,"surprise":1}"#)));
}

// Mark a test - Purpose: A data file passed as a configuration file by mistake
#[test]
// Define the test - Purpose: The error never repeats the content of that file
fn wrong_configuration_file_is_not_echoed() {
    // Make a folder - Purpose: Hold the files
    let folder = Folder::folder_new();
    // Try a text value and a number where structures belong - Purpose: Both appear in the parser message
    for content in [r#""MARKERVALUE""#, r#"{"schema_version":"MARKERVALUE","key_domains":[]}"#] {
        // Run with it as the key map - Purpose: Schema error
        let (code, _, errors) = one_table_run(&folder, "csv", "a\n1\n", "a\n1\n", content, POLICY);
        // Check - Purpose: No echo
        assert!(code == 2 && !errors.contains("MARKER"), "{errors}");
        // Run with it as the policy - Purpose: Schema error
        let (code, _, errors) = one_table_run(&folder, "csv", "a\n1\n", "a\n1\n", NO_KEYS, content);
        // Check - Purpose: No echo
        assert!(code == 2 && !errors.contains("MARKER"), "{errors}");
    }
}

// Mark a test - Purpose: Row, orphan and join tolerances
#[test]
// Define the test - Purpose: Declared amounts of lost rows and links are accepted
fn row_orphan_and_join_tolerances_are_honoured() {
    // Make a folder - Purpose: Hold the files
    let folder = Folder::folder_new();
    // Break one order of four - Purpose: One new orphan and one lost join row
    let broken = ORDERS_MASKED.replace("O4,X3", "O4,Q9");
    // Allow one orphan and a quarter of the join rows - Purpose: The key mapping check still applies
    let policy = r#"{"schema_version":1,"keys":{"maximum_new_orphan_rows":1,"maximum_join_row_count_change_ratio":0.25}}"#;
    // Run - Purpose: Only the split of one key remains
    let (_, output, _) = two_table_run(&folder, CUSTOMERS_MASKED, &broken, KEYS, policy);
    // Check - Purpose: Mapping checks have no tolerance
    assert_eq!(codes(&report(&output)), ["key_split"], "{output}");
    // Allow one quarter of rows to vanish - Purpose: Exactly at the limit
    let (_, output, _) = one_table_run(&folder, "csv", "a\n1\n1\n1\n1\n", "a\n1\n1\n1\n", r#"{"schema_version":1,"tables":{"main":{"row_pairing":"none"}},"key_domains":[]}"#, r#"{"schema_version":1,"tables":{"main":{"maximum_row_count_change_ratio":0.25}}}"#);
    // Check - Purpose: No finding
    assert!(codes(&report(&output)).is_empty(), "{output}");
}
