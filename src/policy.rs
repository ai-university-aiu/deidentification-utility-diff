// Import the error helpers - Purpose: A bad policy is exit code two
use crate::error_model::{error_model_schema, Outcome};
// Import the strict parser - Purpose: Refuse repeated keys
use crate::strict_json::{strict_json_explain, strict_json_parse, StrictFailure};
// Import the derive trait - Purpose: Read the document into structures
use serde::Deserialize;
// Import the ordered map - Purpose: Deterministic order
use std::collections::BTreeMap;

// Allow reading, copying and defaults - Purpose: Default tolerances
#[derive(Debug, Clone, Copy, Default, Deserialize)]
// Refuse unknown fields and fill missing ones - Purpose: Catch spelling mistakes; zero tolerance by default
#[serde(deny_unknown_fields, default)]
// Define the structure called Defaults - Purpose: Tolerances that apply everywhere unless overridden
pub struct Defaults {
    // Field holding the row tolerance - Purpose: Share of original rows
    pub maximum_row_count_change_ratio: f64,
    // Field holding the distinct tolerance - Purpose: Share of original distinct values
    pub maximum_distinct_count_change_ratio: f64,
    // Field holding the null tolerance - Purpose: Difference of null rates
    pub maximum_null_rate_change: f64,
    // Field holding the range tolerance - Purpose: Share of original width
    pub maximum_range_change_ratio: f64,
}

// Allow reading and defaults - Purpose: Per table tolerance
#[derive(Debug, Default, Deserialize)]
// Refuse unknown fields and fill missing ones - Purpose: Catch spelling mistakes
#[serde(deny_unknown_fields, default)]
// Define the structure called TablePolicy - Purpose: Row tolerance of one table
pub struct TablePolicy { pub maximum_row_count_change_ratio: Option<f64> }

// Allow reading, copying and defaults - Purpose: Per column rule
#[derive(Debug, Default, Clone, Copy, Deserialize)]
// Refuse unknown fields and fill missing ones - Purpose: Catch spelling mistakes
#[serde(deny_unknown_fields, default)]
// Define the structure called ColumnPolicy - Purpose: Tolerances and flags of one column
pub struct ColumnPolicy {
    // Field holding the distinct override - Purpose: Optional
    pub maximum_distinct_count_change_ratio: Option<f64>,
    // Field holding the null override - Purpose: Optional
    pub maximum_null_rate_change: Option<f64>,
    // Field holding the range override - Purpose: Optional
    pub maximum_range_change_ratio: Option<f64>,
    // Field allowing a kind change - Purpose: For banding and redaction
    pub allow_kind_change: bool,
    // Field allowing removal - Purpose: For dropped identifiers
    pub allow_removed: bool,
    // Field skipping the column - Purpose: For free text
    pub ignore: bool,
}

// Allow reading, copying and defaults - Purpose: Key tolerances
#[derive(Debug, Default, Clone, Copy, Deserialize)]
// Refuse unknown fields and fill missing ones - Purpose: Catch spelling mistakes
#[serde(deny_unknown_fields, default)]
// Define the structure called KeyPolicy - Purpose: Orphan and join tolerances
pub struct KeyPolicy {
    // Field holding the orphan tolerance - Purpose: A row count
    pub maximum_new_orphan_rows: u64,
    // Field holding the join tolerance - Purpose: Share of original join rows
    pub maximum_join_row_count_change_ratio: f64,
}

// Define a function called policy_default_null_values - Purpose: Empty text means missing unless declared otherwise
pub fn policy_default_null_values() -> Vec<String> { vec![String::new()] }

// Allow reading - Purpose: The whole policy document
#[derive(Debug, Deserialize)]
// Refuse unknown fields - Purpose: Catch spelling mistakes
#[serde(deny_unknown_fields)]
// Define the structure called Policy - Purpose: The declared tolerance contract
pub struct Policy {
    // Field holding the version - Purpose: Must be one
    pub schema_version: u64,
    // Default to the empty text - Purpose: The usual null
    #[serde(default = "policy_default_null_values")]
    // Field holding the null texts - Purpose: Values that mean missing
    pub null_values: Vec<String>,
    // Default to zero tolerances - Purpose: Every change must be declared
    #[serde(default)]
    // Field holding the defaults - Purpose: Apply everywhere
    pub defaults: Defaults,
    // Default to none - Purpose: Optional section
    #[serde(default)]
    // Field holding the table rules - Purpose: Per table rows
    pub tables: BTreeMap<String, TablePolicy>,
    // Default to none - Purpose: Optional section
    #[serde(default)]
    // Field holding the column rules - Purpose: Per column tolerances
    pub columns: BTreeMap<String, ColumnPolicy>,
    // Default to zero - Purpose: Optional section
    #[serde(default)]
    // Field holding the key rules - Purpose: Orphan and join tolerances
    pub keys: KeyPolicy,
}

// Define a function called policy_parse with bytes - Purpose: Read and check the policy
pub fn policy_parse(bytes: &[u8]) -> Outcome<Policy> {
    // Parse strictly - Purpose: Refuse repeated keys
    strict_json_parse(bytes).map_err(|failure| match failure {
        // Arm for a repeated key - Purpose: Name it, since this is a configuration file
        StrictFailure::RepeatedKey(key) => error_model_schema(format!("the policy repeats the key {key}")),
        // Arm for broken text - Purpose: Say which file
        StrictFailure::NotJson => error_model_schema("the policy is not valid JSON"),
    })?;
    // Read the structure - Purpose: Read from the bytes because numbers keep their written form
    let policy: Policy = serde_json::from_slice(bytes).map_err(|error| error_model_schema(format!("the policy does not match its schema: {}", strict_json_explain(&error))))?;
    // Conditional block: an unknown version - Purpose: Refuse what is not understood
    if policy.schema_version != 1 { return Err(error_model_schema("the policy schema_version must be 1")); }
    // Gather the default tolerances - Purpose: Check them together
    let mut numbers = vec![policy.defaults.maximum_row_count_change_ratio, policy.defaults.maximum_distinct_count_change_ratio, policy.defaults.maximum_null_rate_change, policy.defaults.maximum_range_change_ratio, policy.keys.maximum_join_row_count_change_ratio];
    // Add the table tolerances - Purpose: Check them too
    numbers.extend(policy.tables.values().filter_map(|table| table.maximum_row_count_change_ratio));
    // Add the column tolerances - Purpose: Check them too
    numbers.extend(policy.columns.values().flat_map(|column| [column.maximum_distinct_count_change_ratio, column.maximum_null_rate_change, column.maximum_range_change_ratio]).flatten());
    // Conditional block: negative or endless numbers - Purpose: A tolerance is zero or more
    if numbers.iter().any(|number| !number.is_finite() || *number < 0.0) { return Err(error_model_schema("every tolerance must be a number of zero or more")); }
    // Return the policy - Purpose: Hand it to the comparison
    Ok(policy)
}
