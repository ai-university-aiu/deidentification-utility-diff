// Build these tests only with the cloud feature - Purpose: The default build has no cloud code
#![cfg(feature = "cloud_storage")]
// Import the store pieces - Purpose: Seed, read back and clean up through the standard client
use object_store::{path::Path as ObjectPath, ObjectStore, ObjectStoreExt};
// Import shared pointers - Purpose: Stores are shared
use std::sync::Arc;

// Define the public development key of the Azure look-alike - Purpose: Published by Microsoft in its documentation, never a real secret
const AZURE_KEY: &str = "Eby8vdM02xNOcqFlqUwJPLlmEtlCDXJ1OUzFT50uSRZ6IFsuFq2UVErCz4I6tq/K1SZFPTOtr/KBHBeksoGMGw==";

// Define a function called shell with a script and arguments - Purpose: Run curl and friends against loopback only
fn shell(script: &str, arguments: &[&str]) -> String {
    // Run the script - Purpose: Arguments are passed as positions, never pasted into the script
    let output = std::process::Command::new("bash").args(["-c", script, "shell"]).args(arguments).output().expect("bash is required");
    // Return the text - Purpose: Usually a status code
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

// Define a function called azure_container with a method and a name - Purpose: Create or delete a container with a signed request
fn azure_container(method: &str, container: &str) -> String {
    // Sign and send - Purpose: Shared key signing with the public development key
    shell(r#"date=$(date -u '+%a, %d %b %Y %H:%M:%S GMT'); text=$(printf '%s\n\n\n\n\n\n\n\n\n\n\n\nx-ms-date:%s\nx-ms-version:2021-08-06\n/devstoreaccount1/devstoreaccount1/%s\nrestype:container' "$1" "$date" "$2"); key=$(printf '%s' "$3" | base64 -d | od -An -tx1 | tr -d ' \n'); signature=$(printf '%s' "$text" | openssl dgst -sha256 -mac HMAC -macopt hexkey:$key -binary | base64 -w0); curl -s -o /dev/null -w '%{http_code}' -X "$1" -H "x-ms-date: $date" -H 'x-ms-version: 2021-08-06' -H 'Content-Type:' -H 'Content-Length: 0' -H "Authorization: SharedKey devstoreaccount1:$signature" "http://127.0.0.1:10000/devstoreaccount1/$2?restype=container""#, &[method, container, AZURE_KEY])
}

// Define a function called environment with a platform name - Purpose: The standard variables that point the real program at one emulator
fn environment(platform: &str) -> Vec<(&'static str, &'static str)> {
    // Choose by platform - Purpose: Dummy credentials only
    match platform {
        // Arm for Amazon - Purpose: The moto server
        "amazon" => vec![("AWS_ENDPOINT", "http://127.0.0.1:5001"), ("AWS_ALLOW_HTTP", "true"), ("AWS_ACCESS_KEY_ID", "dummy"), ("AWS_SECRET_ACCESS_KEY", "dummy"), ("AWS_REGION", "us-east-1")],
        // Arm for Azure - Purpose: Azurite
        "azure" => vec![("AZURE_STORAGE_USE_EMULATOR", "true")],
        // Arm for Google - Purpose: The fake server
        _ => vec![("STORAGE_EMULATOR_HOST", "127.0.0.1:4443")],
    }
}

// Define a function called store with a platform and a bucket - Purpose: A standard client for seeding and reading back
fn store(platform: &str, bucket: &str) -> Arc<dyn ObjectStore> {
    // Choose by platform - Purpose: Point each client at loopback
    match platform {
        // Arm for Amazon - Purpose: The moto server
        "amazon" => Arc::new(object_store::aws::AmazonS3Builder::new().with_endpoint("http://127.0.0.1:5001").with_allow_http(true).with_access_key_id("dummy").with_secret_access_key("dummy").with_region("us-east-1").with_bucket_name(bucket).build().unwrap()),
        // Arm for Azure - Purpose: Azurite
        _ => Arc::new(object_store::azure::MicrosoftAzureBuilder::new().with_use_emulator(true).with_container_name(bucket).build().unwrap()),
    }
}

// Define a function called round with a platform and whether writes work - Purpose: Seed, run the real program, read the report back and clean up
fn round(platform: &str, writes: bool) {
    // Conditional block: off unless asked - Purpose: Say plainly that nothing ran
    if std::env::var("EMULATOR_TESTS").as_deref() != Ok("1") { println!("SKIPPED {platform}: set EMULATOR_TESTS=1 to run against the local emulator"); return; }
    // Name a bucket of this tool only - Purpose: Other builds share the emulators
    let bucket = format!("deidentification-utility-diff-{platform}-{}", std::process::id());
    // Create the bucket - Purpose: It must exist first
    let created = match platform { "amazon" => shell(r#"curl -s -o /dev/null -w '%{http_code}' -X PUT "http://127.0.0.1:5001/$1""#, &[&bucket]), "azure" => azure_container("PUT", &bucket), _ => shell(r#"curl -s -o /dev/null -w '%{http_code}' -H 'content-type: application/json' -d "{\"name\":\"$1\"}" http://127.0.0.1:4443/storage/v1/b"#, &[&bucket]) };
    // Check the creation - Purpose: A silent emulator must fail the test
    assert!(created == "200" || created == "201", "{platform} emulator did not create the bucket: {created}");
    // Name the address base - Purpose: Each platform has its form
    let base = match platform { "amazon" => format!("s3://{bucket}"), "azure" => format!("abfss://{bucket}@devstoreaccount1.dfs.core.windows.net"), _ => format!("gs://{bucket}") };
    // Make the runtime - Purpose: The seeding calls are asynchronous
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    // Define the inputs - Purpose: Synthetic tables with a merged key
    let inputs = [("o.csv", "k\nA\nB\n"), ("m.csv", "k\nX\nX\n"), ("k.json", r#"{"schema_version":1,"key_domains":[{"name":"k","parent":{"table":"main","column":"k"}}]}"#), ("p.json", r#"{"schema_version":1}"#)];
    // Loop block: seed each input - Purpose: Through the client or the fake server's own upload
    for (name, text) in inputs {
        // Conditional block: the fake Google server refuses the standard upload - Purpose: Use its JSON upload
        if platform == "google" { assert_eq!(shell(r#"curl -s -o /dev/null -w '%{http_code}' -H 'content-type: application/octet-stream' --data-binary "$3" "http://127.0.0.1:4443/upload/storage/v1/b/$1/o?uploadType=media&name=$2""#, &[&bucket, name, text]), "200"); } else { runtime.block_on(store(platform, &bucket).put(&ObjectPath::from(name), text.as_bytes().to_vec().into())).unwrap(); }
    }
    // Build the arguments - Purpose: All inputs from the cloud form
    let mut arguments: Vec<String> = vec!["check".into(), "--original".into(), format!("{base}/o.csv"), "--masked".into(), format!("{base}/m.csv"), "--keys".into(), format!("{base}/k.json"), "--policy".into(), format!("{base}/p.json")];
    // Conditional block: write the report where writing works - Purpose: Prove the write path
    if writes { arguments.extend(["--output_file".into(), format!("{base}/r.json")]); }
    // Run the real program - Purpose: End to end with the standard variables
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_deidentification_utility_diff")).args(&arguments).envs(environment(platform)).output().unwrap();
    // Read the report - Purpose: From the object or the standard output
    let report = if writes { String::from_utf8(runtime.block_on(async { store(platform, &bucket).get(&ObjectPath::from("r.json")).await?.bytes().await }).unwrap().to_vec()).unwrap() } else { String::from_utf8_lossy(&output.stdout).to_string() };
    // Clean up - Purpose: Leave the shared emulators as they were
    for name in ["o.csv", "m.csv", "k.json", "p.json", "r.json"] {
        // Delete one object - Purpose: By the matching interface
        if platform == "google" { shell(r#"curl -s -o /dev/null -X DELETE "http://127.0.0.1:4443/storage/v1/b/$1/o/$2""#, &[&bucket, name]); } else { let _ = runtime.block_on(store(platform, &bucket).delete(&ObjectPath::from(name))); }
    }
    // Delete the bucket - Purpose: Remove what this test made
    match platform { "amazon" => drop(shell(r#"curl -s -o /dev/null -X DELETE "http://127.0.0.1:5001/$1""#, &[&bucket])), "azure" => drop(azure_container("DELETE", &bucket)), _ => drop(shell(r#"curl -s -o /dev/null -X DELETE "http://127.0.0.1:4443/storage/v1/b/$1""#, &[&bucket])) }
    // Check the result - Purpose: A finding and the expected code
    assert!(output.status.code() == Some(1) && report.contains("key_collision"), "{platform}: {:?} {}", output.status.code(), String::from_utf8_lossy(&output.stderr));
}

// Mark a test - Purpose: Amazon look-alike, read and write
#[test]
// Define the test - Purpose: Run the round
fn amazon_emulator_reads_and_writes() { round("amazon", true); }

// Mark a test - Purpose: Azure look-alike, read and write
#[test]
// Define the test - Purpose: Run the round
fn azure_emulator_reads_and_writes() { round("azure", true); }

// Mark a test - Purpose: Google look-alike, read only
#[test]
// Define the test - Purpose: Writes are refused by this emulator and are not claimed
fn google_emulator_reads() { round("google", false); }
