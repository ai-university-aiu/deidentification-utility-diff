// Import the error helpers - Purpose: A bad key map is exit code two
use crate::error_model::{error_model_configuration, error_model_schema, Outcome};
// Import the strict parser - Purpose: Refuse repeated keys
use crate::strict_json::{strict_json_explain, strict_json_parse, StrictFailure};
// Import the derive trait - Purpose: Read the document into structures
use serde::Deserialize;
// Import the ordered map and set - Purpose: Deterministic order
use std::collections::{BTreeMap, BTreeSet};

// Allow reading and copying - Purpose: One column of one table
#[derive(Debug, Clone, Deserialize)]
// Refuse unknown fields - Purpose: Catch spelling mistakes
#[serde(deny_unknown_fields)]
// Define the structure called Member - Purpose: Name one key column
pub struct Member {
    // Field holding the table name - Purpose: Which table
    pub table: String,
    // Field holding the column name - Purpose: Which column
    pub column: String,
}

// Allow reading - Purpose: One kind of key
#[derive(Debug, Deserialize)]
// Refuse unknown fields - Purpose: Catch spelling mistakes
#[serde(deny_unknown_fields)]
// Define the structure called Domain - Purpose: Columns that hold the same kind of key
pub struct Domain {
    // Field holding the name - Purpose: Shown in reports
    pub name: String,
    // Field holding the parent - Purpose: The column that children point at
    pub parent: Option<Member>,
    // Default to no children - Purpose: A domain may only need the one to one check
    #[serde(default)]
    // Field holding the children - Purpose: Foreign key columns
    pub children: Vec<Member>,
}

// Implement the domain - Purpose: Walk parent and children together
impl Domain {
    // Define a function called keys_file_members - Purpose: All key columns of the domain
    pub fn keys_file_members(&self) -> impl Iterator<Item = &Member> { self.parent.iter().chain(self.children.iter()) }
}

// Allow reading - Purpose: The raw per table rule
#[derive(Debug, Deserialize)]
// Refuse unknown fields - Purpose: Catch spelling mistakes
#[serde(deny_unknown_fields)]
// Define the structure called TableRule - Purpose: How rows of one table are paired
struct TableRule { row_pairing: Option<serde_json::Value> }

// Allow comparing and printing - Purpose: The chosen pairing
#[derive(Debug, Clone, PartialEq, Eq)]
// Define the enumeration called Pairing - Purpose: The three ways to say which row became which
pub enum Pairing {
    // Variant for pairing by position - Purpose: The default
    Position,
    // Variant for no pairing - Purpose: Rows are in unknown order
    None,
    // Variant for an unchanged identifying column - Purpose: Rows may be reordered
    Column(String),
}

// Implement the pairing name - Purpose: Shown in reports
impl Pairing {
    // Define a function called keys_file_pairing_name - Purpose: A stable word for reports
    pub fn keys_file_pairing_name(&self) -> &'static str { match self { Pairing::Position => "row_position", Pairing::None => "none", Pairing::Column(_) => "column" } }
}

// Allow reading - Purpose: The raw document
#[derive(Debug, Deserialize)]
// Refuse unknown fields - Purpose: Catch spelling mistakes
#[serde(deny_unknown_fields)]
// Define the structure called Document - Purpose: The key map as written
struct Document {
    // Field holding the version - Purpose: Must be one
    schema_version: u64,
    // Default to no table rules - Purpose: Pairing by position
    #[serde(default)]
    // Field holding the table rules - Purpose: Per table pairing
    tables: BTreeMap<String, TableRule>,
    // Field holding the domains - Purpose: The declared key map
    key_domains: Vec<Domain>,
}

// Define the structure called KeyMap - Purpose: The checked key map
pub struct KeyMap {
    // Field holding the pairing per table - Purpose: Only declared tables appear
    pub pairings: BTreeMap<String, Pairing>,
    // Field holding the domains - Purpose: In declared order
    pub key_domains: Vec<Domain>,
}

// Define a function called keys_file_parse with bytes - Purpose: Read and check the key map
pub fn keys_file_parse(bytes: &[u8]) -> Outcome<KeyMap> {
    // Parse strictly - Purpose: Refuse repeated keys
    let value = strict_json_parse(bytes).map_err(|failure| match failure {
        // Arm for a repeated key - Purpose: Name it, since this is a configuration file
        StrictFailure::RepeatedKey(key) => error_model_schema(format!("the key map repeats the key {key}")),
        // Arm for broken text - Purpose: Say which file
        StrictFailure::NotJson => error_model_schema("the key map is not valid JSON"),
    })?;
    // Read the structure - Purpose: Unknown and missing fields are refused
    let document: Document = serde_json::from_value(value).map_err(|error| error_model_schema(format!("the key map does not match its schema: {}", strict_json_explain(&error))))?;
    // Conditional block: an unknown version - Purpose: Refuse what is not understood
    if document.schema_version != 1 { return Err(error_model_schema("the key map schema_version must be 1")); }
    // Create the pairing map - Purpose: Read each rule
    let mut pairings = BTreeMap::new();
    // Loop block: read each table rule - Purpose: Three forms are accepted
    for (table, rule) in document.tables {
        // Choose by the written form - Purpose: Word or object
        let pairing = match &rule.row_pairing {
            // Arm for nothing declared - Purpose: The default
            None => Pairing::Position,
            // Arm for a word - Purpose: row_position or none
            Some(serde_json::Value::String(word)) if word == "row_position" => Pairing::Position,
            // Arm for no pairing - Purpose: The word none
            Some(serde_json::Value::String(word)) if word == "none" => Pairing::None,
            // Arm for a column object - Purpose: Exactly one member named column
            Some(serde_json::Value::Object(members)) if members.len() == 1 && members.get("column").is_some_and(|value| value.is_string()) => Pairing::Column(members["column"].as_str().unwrap_or_default().to_string()),
            // Arm for anything else - Purpose: Refuse it
            Some(_) => return Err(error_model_schema(format!("the row_pairing of table {table} must be row_position, none, or a column object"))),
        };
        // Store the pairing - Purpose: Per table
        pairings.insert(table, pairing);
    }
    // Create the sets - Purpose: Find repeats
    let (mut names, mut columns) = (BTreeSet::new(), BTreeSet::new());
    // Loop block: check each domain - Purpose: Names and columns are unique
    for domain in &document.key_domains {
        // Conditional block: a repeated name - Purpose: Reports need unique names
        if !names.insert(&domain.name) { return Err(error_model_configuration(format!("the key domain {} is declared twice", domain.name))); }
        // Conditional block: no member - Purpose: An empty domain checks nothing
        if domain.keys_file_members().next().is_none() { return Err(error_model_configuration(format!("the key domain {} has no column", domain.name))); }
        // Loop block: check each member - Purpose: A column belongs to one domain once
        for member in domain.keys_file_members() {
            // Conditional block: a column used twice - Purpose: Refuse it
            if !columns.insert((&member.table, &member.column)) { return Err(error_model_configuration(format!("the column {}.{} is declared twice", member.table, member.column))); }
        }
    }
    // Return the key map - Purpose: Hand it to the comparison
    Ok(KeyMap { pairings, key_domains: document.key_domains })
}
