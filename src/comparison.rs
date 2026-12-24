// Import the profile - Purpose: Counts of one column
use crate::column_profile::{column_profile_build, Kind, Profile};
// Import the error helpers - Purpose: Unknown names are configuration errors
use crate::error_model::{error_model_configuration, error_model_input, Outcome};
// Import the key checks - Purpose: Pairing and domains
use crate::key_checks::{key_checks_change_ratio, key_checks_check_domain, key_checks_orphans, key_checks_pair_rows, Side};
// Import the key map - Purpose: The declared keys
use crate::keys_file::{keys_file_parse, Pairing};
// Import the policy - Purpose: The declared tolerances
use crate::policy::{policy_default_null_values, policy_parse, ColumnPolicy, Policy};
// Import the report types - Purpose: Build the answer
use crate::report_writer::{Answer, ColumnReport, Finding, OrphansReport, Report, TableReport};
// Import the storage trait - Purpose: Read through it
use crate::storage_adapter::StorageAdapter;
// Import the reader - Purpose: Load tables
use crate::table_reader::{table_reader_read_table, Limits, Table};
// Import reading - Purpose: Load configuration files
use std::io::Read;
// Import ordered maps and sets - Purpose: Deterministic order
use std::collections::{BTreeMap, BTreeSet, HashSet};

// Define the tool name - Purpose: Written in every report
const TOOL: &str = "deidentification_utility_diff";
// Define the version - Purpose: Written in every report
const VERSION: &str = env!("CARGO_PKG_VERSION");
// Define the configuration limit - Purpose: One mebibyte per configuration file
const MAXIMUM_CONFIGURATION_BYTES: u64 = 1 << 20;

// Define a function called comparison_read_configuration with storage and a location - Purpose: Load a small configuration file
fn comparison_read_configuration(storage: &dyn StorageAdapter, location: &str) -> Outcome<Vec<u8>> {
    // Open the stream - Purpose: One byte past the limit shows an overflow
    let stream = storage.storage_adapter_open(location, MAXIMUM_CONFIGURATION_BYTES)?;
    // Create the buffer - Purpose: Hold the bytes
    let mut bytes = Vec::new();
    // Read it all - Purpose: Never past the limit
    stream.take(MAXIMUM_CONFIGURATION_BYTES).read_to_end(&mut bytes).map_err(|_| error_model_input(format!("reading {location} failed")))?;
    // Return the bytes - Purpose: Hand them to the parser
    Ok(bytes)
}

// Define a function called comparison_read_sides with storage, both lists, limits and null values - Purpose: Load every table of both sides
fn comparison_read_sides(storage: &dyn StorageAdapter, originals: &[(String, String)], masked: &[(String, String)], limits: Limits, null_values: &[String]) -> Outcome<BTreeMap<String, Side>> {
    // Index the masked side - Purpose: Match by table name
    let others: BTreeMap<&String, &String> = masked.iter().map(|(name, location)| (name, location)).collect();
    // Conditional block: the two sides must name the same tables once - Purpose: Never skip a table quietly
    if others.len() != masked.len() || originals.iter().map(|(name, _)| name).collect::<BTreeSet<_>>() != others.keys().copied().collect() || originals.len() != masked.len() { return Err(error_model_configuration("--original and --masked must name the same tables, each once")); }
    // Create the map - Purpose: Ordered by table name
    let mut sides = BTreeMap::new();
    // Loop block: load each table - Purpose: Both forms
    for (name, location) in originals {
        // Read the original - Purpose: Before
        let original = table_reader_read_table(storage, location, limits, null_values)?;
        // Read the masked form - Purpose: After
        let masked = table_reader_read_table(storage, others[name], limits, null_values)?;
        // Store the side - Purpose: Pairs come later
        sides.insert(name.clone(), Side { original, masked, pairs: None });
    }
    // Return the sides - Purpose: Hand them back
    Ok(sides)
}

// Define a function called comparison_column_rules with the policy and tables - Purpose: Resolve each policy column name to one real column
fn comparison_column_rules(policy: &Policy, sides: &BTreeMap<String, Side>) -> Outcome<BTreeMap<(String, String), ColumnPolicy>> {
    // Create the map - Purpose: By table and column
    let mut rules = BTreeMap::new();
    // Loop block: resolve each name - Purpose: Unknown names are refused
    for (name, rule) in &policy.columns {
        // Try the table.column form - Purpose: The full name
        let qualified = name.split_once('.').filter(|(table, column)| sides.get(*table).is_some_and(|side| side.original.table_column(column).is_some()));
        // Fall back to a bare column when there is one table - Purpose: The short name
        let target = qualified.or_else(|| sides.iter().next().filter(|(_, side)| sides.len() == 1 && side.original.table_column(name).is_some()).map(|(table, _)| (table.as_str(), name.as_str())));
        // Require a match - Purpose: A spelling mistake must not switch a check off
        let (table, column) = target.ok_or_else(|| error_model_configuration(format!("the policy names the column {name}, which is not in the original data")))?;
        // Conditional block: the same column named twice - Purpose: Refuse two rules
        if rules.insert((table.to_string(), column.to_string()), *rule).is_some() { return Err(error_model_configuration(format!("the policy names the column {table}.{column} twice"))); }
    }
    // Return the rules - Purpose: Hand them back
    Ok(rules)
}

// Define a function called comparison_range_change with two profiles - Purpose: Movement of the ends relative to the original width
fn comparison_range_change(original: &Profile, masked: &Profile) -> f64 {
    // Find the larger movement - Purpose: Either end
    let shift = (original.minimum - masked.minimum).abs().max((original.maximum - masked.maximum).abs());
    // Conditional block: nothing moved - Purpose: Zero even for a single value
    if shift == 0.0 { return 0.0; }
    // Divide by the width - Purpose: A share
    let ratio = shift / (original.maximum - original.minimum);
    // Return it - Purpose: An impossible division counts as unbounded
    if ratio.is_nan() { f64::INFINITY } else { ratio }
}

// Define a function called comparison_exceeds with a change and a tolerance - Purpose: Allow exactly the limit
fn comparison_exceeds(observed: f64, allowed: f64) -> bool { observed > allowed + 1e-12 }

// Define a function called comparison_ratio_finding - Purpose: Build a finding about a measured change
fn comparison_ratio_finding(code: &'static str, table: &str, column: Option<&str>, observed: f64, allowed: f64, what: &str) -> Finding {
    // Round for reading - Purpose: Six places are enough; unbounded becomes null
    let shown = Some((observed * 1e6).round() / 1e6).filter(|number| number.is_finite());
    // Name the place - Purpose: Table or table and column
    let place = column.map_or(table.to_string(), |column| format!("{table}.{column}"));
    // Write the change - Purpose: A word when unbounded
    let amount = shown.map_or("unbounded".to_string(), |number| number.to_string());
    // Return the finding - Purpose: No values, only the ratio
    Finding { code, table: Some(table.to_string()), column: column.map(String::from), observed: shown, allowed: Some(allowed), message: format!("{place}: {what} {amount}, allowed {allowed}"), ..Finding::default() }
}

// Define the structure called Rules - Purpose: What every table is judged against
struct Rules<'a> {
    // Field holding the policy - Purpose: Tolerances
    policy: &'a Policy,
    // Field holding the column rules - Purpose: Resolved names
    columns: BTreeMap<(String, String), ColumnPolicy>,
    // Field holding the key columns - Purpose: Keys skip range checks
    keys: BTreeSet<(String, String)>,
    // Field saying whether to judge - Purpose: A summary only counts
    judge: bool,
}

// Define a function called comparison_table with a table, its rules and flags - Purpose: Compare counts and columns of one table
fn comparison_table(name: &str, side: &Side, pairing: &Pairing, rules: &Rules, findings: &mut Vec<Finding>, notes: &mut Vec<String>) -> TableReport {
    // Unpack the rules - Purpose: Short names below
    let (policy, keys, judge) = (rules.policy, &rules.keys, rules.judge);
    // Read the row tolerance - Purpose: Table rule or default
    let row_limit = policy.tables.get(name).and_then(|table| table.maximum_row_count_change_ratio).unwrap_or(policy.defaults.maximum_row_count_change_ratio);
    // Measure the row change - Purpose: Share of original rows
    let row_change = key_checks_change_ratio(side.original.rows as u64, side.masked.rows as u64);
    // Conditional block: too many rows lost or gained - Purpose: Report it
    if judge && comparison_exceeds(row_change, row_limit) { findings.push(comparison_ratio_finding("row_count_changed", name, None, row_change, row_limit, "row count change")); }
    // Conditional block: nothing to compare against - Purpose: Say so rather than pass quietly
    if judge && side.original.rows == 0 { notes.push(format!("table {name} has no rows in the original")); }
    // Create the column list - Purpose: One entry per original column
    let mut columns = Vec::new();
    // Loop block: compare each original column - Purpose: Counts, kind and range
    for column in &side.original.columns {
        // Profile the original - Purpose: Before
        let before = column_profile_build(column);
        // Profile the masked column when present - Purpose: After
        let after = side.masked.table_column(&column.name).map(column_profile_build);
        // Add the report entry - Purpose: Counts and kinds only
        columns.push(ColumnReport { name: column.name.clone(), original_distinct: before.distinct, masked_distinct: after.map(|found| found.distinct), original_null_count: before.nulls, masked_null_count: after.map(|found| found.nulls), original_kind: before.kind.column_profile_kind_name(), masked_kind: after.map(|found| found.kind.column_profile_kind_name()) });
        // Look up the rule - Purpose: Column overrides
        let key = (name.to_string(), column.name.clone());
        // Note whether it is a key - Purpose: Keys are meant to differ
        let is_key = keys.contains(&key);
        // Take the rule or the empty one - Purpose: No override
        let rule = rules.columns.get(&key).copied().unwrap_or_default();
        // Conditional block: a removed column - Purpose: A removed key is always a finding
        let Some(after) = after else {
            // Conditional block: not allowed - Purpose: Report it
            if judge && (is_key || !(rule.allow_removed || rule.ignore)) { findings.push(Finding { code: "column_removed", table: Some(name.to_string()), column: Some(column.name.clone()), message: format!("{name}.{}: the column is missing from the masked table", column.name), ..Finding::default() }); }
            // Skip the other checks - Purpose: Nothing to compare
            continue;
        };
        // Conditional block: summary or ignored column - Purpose: No judgement
        if !judge || rule.ignore { continue; }
        // Measure the distinct change - Purpose: Collapse or split of values
        let distinct_change = key_checks_change_ratio(before.distinct, after.distinct);
        // Choose the tolerance - Purpose: Override or default
        let distinct_limit = rule.maximum_distinct_count_change_ratio.unwrap_or(policy.defaults.maximum_distinct_count_change_ratio);
        // Conditional block: beyond tolerance - Purpose: Report it
        if comparison_exceeds(distinct_change, distinct_limit) { findings.push(comparison_ratio_finding("distinct_count_changed", name, Some(&column.name), distinct_change, distinct_limit, "distinct count change")); }
        // Measure the null change - Purpose: Difference of rates
        let null_change = (before.null_rate - after.null_rate).abs();
        // Choose the tolerance - Purpose: Override or default
        let null_limit = rule.maximum_null_rate_change.unwrap_or(policy.defaults.maximum_null_rate_change);
        // Conditional block: beyond tolerance - Purpose: Report it
        if comparison_exceeds(null_change, null_limit) { findings.push(comparison_ratio_finding("null_rate_changed", name, Some(&column.name), null_change, null_limit, "null rate change")); }
        // Conditional block: range checks apply only to numbers and dates that are not keys - Purpose: Keys are meant to differ
        if is_key || !matches!(before.kind, Kind::Number | Kind::Date) || after.kind == Kind::Empty { continue; }
        // Conditional block: the kind changed - Purpose: A range cannot be compared then
        if after.kind != before.kind {
            // Conditional block: not allowed - Purpose: Report it
            if !rule.allow_kind_change { findings.push(Finding { code: "column_kind_changed", table: Some(name.to_string()), column: Some(column.name.clone()), message: format!("{name}.{}: the column held {} values and now holds {}", column.name, before.kind.column_profile_kind_name(), after.kind.column_profile_kind_name()), ..Finding::default() }); }
            // Skip the range check - Purpose: Different kinds
            continue;
        }
        // Measure the range change - Purpose: Collapsed or moved range
        let range_change = comparison_range_change(&before, &after);
        // Choose the tolerance - Purpose: Override or default
        let range_limit = rule.maximum_range_change_ratio.unwrap_or(policy.defaults.maximum_range_change_ratio);
        // Conditional block: beyond tolerance - Purpose: Report it
        if comparison_exceeds(range_change, range_limit) { findings.push(comparison_ratio_finding("range_changed", name, Some(&column.name), range_change, range_limit, "range change")); }
    }
    // Loop block: note added columns - Purpose: Worth knowing, not a loss
    for column in &side.masked.columns { if side.original.table_column(&column.name).is_none() { notes.push(format!("column {name}.{} exists only in the masked table", column.name)); } }
    // Return the table report - Purpose: Counts only
    TableReport { name: name.to_string(), original_rows: side.original.rows as u64, masked_rows: side.masked.rows as u64, row_pairing: pairing.keys_file_pairing_name(), columns }
}

// Define the structure called CheckRequest - Purpose: What the check command was asked to do
pub struct CheckRequest<'a> {
    // Field holding the original tables - Purpose: Name and location
    pub original: &'a [(String, String)],
    // Field holding the masked tables - Purpose: Name and location
    pub masked: &'a [(String, String)],
    // Field holding the key map location - Purpose: Declared keys
    pub keys: &'a str,
    // Field holding the policy location - Purpose: Declared tolerances
    pub policy: &'a str,
}

// Define a function called comparison_run_check with storage, request and limits - Purpose: Decide whether the structure survived
pub fn comparison_run_check(storage: &dyn StorageAdapter, request: &CheckRequest, limits: Limits) -> Outcome<Answer> {
    // Read the key map first - Purpose: A bad configuration stops before data is read
    let key_map = keys_file_parse(&comparison_read_configuration(storage, request.keys)?)?;
    // Read the policy - Purpose: The tolerance contract
    let policy = policy_parse(&comparison_read_configuration(storage, request.policy)?)?;
    // Read every table - Purpose: Both sides
    let mut sides = comparison_read_sides(storage, request.original, request.masked, limits, &policy.null_values)?;
    // Loop block: verify table names - Purpose: Unknown names are refused
    for name in key_map.pairings.keys().chain(policy.tables.keys()) { if !sides.contains_key(name) { return Err(error_model_configuration(format!("the table {name} is named in the configuration but was not given"))); } }
    // Create the key column set - Purpose: Keys skip range checks
    let mut keys = BTreeSet::new();
    // Loop block: verify key columns - Purpose: They must exist in the original data
    for member in key_map.key_domains.iter().flat_map(|domain| domain.keys_file_members()) {
        // Conditional block: unknown column - Purpose: Refuse it
        if sides.get(&member.table).is_none_or(|side| side.original.table_column(&member.column).is_none()) { return Err(error_model_configuration(format!("the key map names {}.{}, which is not in the original data", member.table, member.column))); }
        // Remember it - Purpose: Mark as key
        keys.insert((member.table.clone(), member.column.clone()));
    }
    // Resolve the column rules - Purpose: Unknown names are refused
    let rules = Rules { policy: &policy, columns: comparison_column_rules(&policy, &sides)?, keys, judge: true };
    // Create the outputs - Purpose: Filled by the checks
    let (mut findings, mut notes, mut tables) = (Vec::new(), Vec::new(), Vec::new());
    // Loop block: check each table - Purpose: Counts, columns and pairing
    for (name, side) in &mut sides {
        // Choose the pairing - Purpose: By position unless declared
        let pairing = key_map.pairings.get(name).cloned().unwrap_or(Pairing::Position);
        // Pair the rows - Purpose: Needed by the key checks
        let (pairs, unmatched) = key_checks_pair_rows(name, &side.original, &side.masked, &pairing)?;
        // Store the pairs - Purpose: Used by the domains
        side.pairs = pairs;
        // Compare the table - Purpose: Counts and columns
        tables.push(comparison_table(name, side, &pairing, &rules, &mut findings, &mut notes));
        // Conditional block: rows without a partner - Purpose: A check that cannot be made is a finding
        if unmatched > 0 { findings.push(Finding { code: "rows_not_pairable", table: Some(name.clone()), count: Some(unmatched), message: format!("{name}: rows that cannot be paired with a row on the other side: {unmatched}"), ..Finding::default() }); }
    }
    // Check each key domain - Purpose: Mapping, orphans and joins
    let key_domains = key_map.key_domains.iter().map(|domain| key_checks_check_domain(domain, &sides, &policy.keys, &mut findings)).collect();
    // Choose the verdict - Purpose: One word answer
    let verdict = if findings.is_empty() { "within_tolerance" } else { "structure_lost" };
    // Return the report - Purpose: Hand it to the writer
    Ok(Answer::Full(Report { tool: TOOL, version: VERSION, command: "check", verdict, findings, tables, key_domains, notes }))
}

// Define a function called comparison_run_summary with storage, both lists and limits - Purpose: Show counts without judging
pub fn comparison_run_summary(storage: &dyn StorageAdapter, original: &[(String, String)], masked: &[(String, String)], limits: Limits) -> Outcome<Answer> {
    // Read every table - Purpose: Both sides
    let sides = comparison_read_sides(storage, original, masked, limits, &policy_default_null_values())?;
    // Use an empty policy - Purpose: Nothing is judged
    let policy = policy_parse(br#"{"schema_version":1}"#)?;
    // Judge nothing - Purpose: A summary only counts
    let rules = Rules { policy: &policy, columns: BTreeMap::new(), keys: BTreeSet::new(), judge: false };
    // Create the outputs - Purpose: Findings stay empty
    let (mut findings, mut notes) = (Vec::new(), Vec::new());
    // Build each table report - Purpose: Counts only
    let tables = sides.iter().map(|(name, side)| comparison_table(name, side, &Pairing::None, &rules, &mut findings, &mut notes)).collect();
    // Return the report - Purpose: Hand it to the writer
    Ok(Answer::Full(Report { tool: TOOL, version: VERSION, command: "summary", verdict: "summary", findings, tables, key_domains: Vec::new(), notes }))
}

// Define the structure called OrphansRequest - Purpose: What the orphans command was asked to do
pub struct OrphansRequest<'a> {
    // Field holding the child location - Purpose: The masked child table
    pub child: &'a str,
    // Field holding the parent location - Purpose: The masked parent table
    pub parent: &'a str,
    // Field holding the child key - Purpose: The foreign key column
    pub key: &'a str,
    // Field holding the parent key - Purpose: The column pointed at
    pub parent_key: &'a str,
    // Field holding the limit - Purpose: Allowed orphan rows
    pub maximum_orphan_rows: u64,
    // Field holding the null texts - Purpose: Values that mean missing
    pub null_values: &'a [String],
}

// Define a function called comparison_run_orphans with storage, request and limits - Purpose: Count child rows with no parent
pub fn comparison_run_orphans(storage: &dyn StorageAdapter, request: &OrphansRequest, limits: Limits) -> Outcome<Answer> {
    // Read the child - Purpose: The rows that point
    let child: Table = table_reader_read_table(storage, request.child, limits, request.null_values)?;
    // Read the parent - Purpose: The rows pointed at
    let parent = table_reader_read_table(storage, request.parent, limits, request.null_values)?;
    // Find the child column - Purpose: It must exist
    let pointer = child.table_column(request.key).ok_or_else(|| error_model_configuration(format!("the column {} is not in {}", request.key, request.child)))?;
    // Find the parent column - Purpose: It must exist
    let target = parent.table_column(request.parent_key).ok_or_else(|| error_model_configuration(format!("the column {} is not in {}", request.parent_key, request.parent)))?;
    // Collect the parent keys - Purpose: Membership test
    let parents: HashSet<&str> = target.values.iter().map(|value| value.as_ref()).collect();
    // Count the orphans - Purpose: Rows and distinct values
    let (orphan_rows, orphan_values) = key_checks_orphans(pointer, &parents);
    // Create the findings - Purpose: At most one
    let mut findings = Vec::new();
    // Conditional block: more than allowed - Purpose: Report it
    if orphan_rows > request.maximum_orphan_rows { findings.push(Finding { code: "orphan_rows", column: Some(request.key.to_string()), count: Some(orphan_rows), allowed: Some(request.maximum_orphan_rows as f64), message: format!("{}: rows that have no parent: {orphan_rows}", request.key), ..Finding::default() }); }
    // Choose the verdict - Purpose: One word answer
    let verdict = if findings.is_empty() { "within_tolerance" } else { "structure_lost" };
    // Return the report - Purpose: Hand it to the writer
    Ok(Answer::Orphans(OrphansReport { tool: TOOL, version: VERSION, command: "orphans", verdict, findings, child_rows: child.rows as u64, orphan_rows, orphan_values }))
}
