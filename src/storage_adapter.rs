// Import the error helpers - Purpose: Report failures with the right exit code
use crate::error_model::{error_model_input, Outcome};
// Import reading and writing traits - Purpose: Streams are the common shape of every input
use std::io::{BufRead, BufReader, Read};

// Define the trait called StorageAdapter - Purpose: The only door between the core and storage, so tests and clouds can replace it
pub trait StorageAdapter {
    // Declare opening a location with a byte limit - Purpose: Give the core a stream that can never exceed the limit
    fn storage_adapter_open(&self, location: &str, maximum_bytes: u64) -> Outcome<Box<dyn BufRead>>;
    // Declare writing bytes to a location - Purpose: Save a report
    fn storage_adapter_write_bytes(&self, location: &str, bytes: &[u8]) -> Outcome<()>;
}

// Define the structure called LocalStorage - Purpose: The adapter for ordinary files
pub struct LocalStorage;

// Implement the adapter for local files - Purpose: Work with no account anywhere
impl StorageAdapter for LocalStorage {
    // Define opening - Purpose: Check the size first and cap the stream as well
    fn storage_adapter_open(&self, location: &str, maximum_bytes: u64) -> Outcome<Box<dyn BufRead>> {
        // Refuse cloud addresses - Purpose: This build or adapter cannot reach them
        if location.contains("://") { return Err(crate::error_model::error_model_location(format!("the location {location} needs the build feature cloud_storage"))); }
        // Read the file facts - Purpose: Learn the kind and size before reading
        let facts = std::fs::metadata(location).map_err(|_| error_model_input(format!("cannot read {location}")))?;
        // Refuse anything that is not a plain file - Purpose: Pipes and devices have no honest size
        if !facts.is_file() { return Err(error_model_input(format!("{location} is not a regular file"))); }
        // Refuse an oversize file - Purpose: Bound memory use
        if facts.len() > maximum_bytes { return Err(error_model_input(format!("{location} is larger than the limit of {maximum_bytes} bytes"))); }
        // Open the file - Purpose: Start the stream
        let file = std::fs::File::open(location).map_err(|_| error_model_input(format!("cannot open {location}")))?;
        // Return a capped buffered stream - Purpose: A file that grows cannot pass the limit
        Ok(Box::new(BufReader::new(file.take(maximum_bytes))))
    }
    // Define writing - Purpose: Save the report file
    fn storage_adapter_write_bytes(&self, location: &str, bytes: &[u8]) -> Outcome<()> {
        // Refuse cloud addresses - Purpose: This adapter cannot reach them
        if location.contains("://") { return Err(crate::error_model::error_model_location(format!("the location {location} needs the build feature cloud_storage"))); }
        // Write the bytes - Purpose: Report failure as an unreachable location
        std::fs::write(location, bytes).map_err(|_| crate::error_model::error_model_location(format!("cannot write {location}")))
    }
}
