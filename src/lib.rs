// Expose the optional cloud adapter - Purpose: Built only with the cloud_storage feature
#[cfg(feature = "cloud_storage")]
// Expose the cloud storage module - Purpose: The three cloud address forms
pub mod cloud_storage;
// Expose the column profile - Purpose: Counts, kind and range of one column
pub mod column_profile;
// Expose the command line - Purpose: The program and the tests enter here
pub mod command_line;
// Expose the comparison - Purpose: The three commands
pub mod comparison;
// Expose the error model - Purpose: Callers inspect kinds and exit codes
pub mod error_model;
// Expose the key checks - Purpose: Row pairing and key domains
pub mod key_checks;
// Expose the key map file - Purpose: The declared key map
pub mod keys_file;
// Expose the location parser - Purpose: Split storage addresses
pub mod location;
// Expose the policy - Purpose: The declared tolerances
pub mod policy;
// Expose the report writer - Purpose: JSON and text reports
pub mod report_writer;
// Expose the storage adapter - Purpose: Tests and clouds supply their own
pub mod storage_adapter;
// Expose the strict JSON parser - Purpose: Refuse repeated keys
pub mod strict_json;
// Expose the table reader - Purpose: CSV and JSON Lines
pub mod table_reader;
