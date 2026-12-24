// Import the error helpers - Purpose: A bad pairing column is a configuration error
use crate::error_model::{error_model_configuration, Outcome};
// Import the key map types - Purpose: Domains and pairing
use crate::keys_file::{Domain, Member, Pairing};
// Import the policy - Purpose: Orphan and join tolerances
use crate::policy::KeyPolicy;
// Import the report types - Purpose: Findings and counts
use crate::report_writer::{DomainReport, Finding, RelationReport};
// Import the table types - Purpose: Read key columns
use crate::table_reader::{Column, Table};
// Import maps and sets - Purpose: Mapping and membership
use std::collections::{BTreeMap, HashMap, HashSet};

// Define the type called Pairs - Purpose: Original row and masked row that belong together
pub type Pairs = Vec<(usize, usize)>;

// Define the type called Mapping - Purpose: Each key with the set of keys it maps to
type Mapping<'a> = HashMap<&'a str, HashSet<&'a str>>;

// Define the structure called Side - Purpose: Both forms of one table and how their rows match
pub struct Side {
    // Field holding the original table - Purpose: Before
    pub original: Table,
    // Field holding the masked table - Purpose: After
    pub masked: Table,
    // Field holding the row pairs - Purpose: None when rows cannot be matched
    pub pairs: Option<Pairs>,
}

// Define a function called key_checks_pair_rows with a table name, both tables and the pairing - Purpose: Say which masked row came from which original row
pub fn key_checks_pair_rows(name: &str, original: &Table, masked: &Table, pairing: &Pairing) -> Outcome<(Option<Pairs>, u64)> {
    // Choose by pairing - Purpose: Three ways
    match pairing {
        // Arm for no pairing - Purpose: Nothing to match
        Pairing::None => Ok((None, 0)),
        // Arm for unequal counts - Purpose: Position means nothing then
        Pairing::Position if original.rows != masked.rows => Ok((None, original.rows.abs_diff(masked.rows) as u64)),
        // Arm for position - Purpose: Row n matches row n
        Pairing::Position => Ok((Some((0..original.rows).map(|row| (row, row)).collect()), 0)),
        // Arm for a pairing column - Purpose: Match by its value
        Pairing::Column(column) => {
            // Find the original column - Purpose: The declared name must exist
            let source = original.table_column(column).ok_or_else(|| error_model_configuration(format!("the pairing column {column} is not in table {name}")))?;
            // Conditional block: it must identify rows - Purpose: No nulls and no repeats
            if source.values.len() != original.rows { return Err(error_model_configuration(format!("the pairing column {column} of table {name} does not identify every row"))); }
            // Conditional block: the masked table lacks the column - Purpose: No row can be matched
            let Some(target) = masked.table_column(column) else { return Ok((None, original.rows as u64)); };
            // Build the lookup - Purpose: A repeated value matches nothing
            let mut places: HashMap<&str, Option<usize>> = HashMap::new();
            // Loop block: record each masked row - Purpose: Mark repeats
            for row in 0..masked.rows { if let Some(value) = target.column_value(row) { places.entry(value).and_modify(|place| *place = None).or_insert(Some(row)); } }
            // Match each original row - Purpose: Collect the pairs
            let pairs: Pairs = (0..original.rows).filter_map(|row| source.column_value(row).and_then(|value| places.get(value).copied().flatten()).map(|other| (row, other))).collect();
            // Count rows without a partner - Purpose: On the larger side
            let unmatched = (original.rows.max(masked.rows) - pairs.len()) as u64;
            // Return the pairs - Purpose: With the count
            Ok((Some(pairs), unmatched))
        }
    }
}

// Define a function called key_checks_frequencies with a column - Purpose: How often each key occurs, without saying which key
fn key_checks_frequencies(column: &Column) -> Vec<u64> {
    // Count each value - Purpose: Per key totals
    let mut counts: HashMap<&str, u64> = HashMap::new();
    // Loop block: add each value - Purpose: Count it
    for value in column.column_present() { *counts.entry(value).or_insert(0) += 1; }
    // Sort the totals - Purpose: Compare as a shape
    let mut totals: Vec<u64> = counts.into_values().collect();
    // Sort them - Purpose: Order independent
    totals.sort_unstable();
    // Return the shape - Purpose: Hand it back
    totals
}

// Define a function called key_checks_orphans with a child and the parent values - Purpose: Count rows and values that match no parent
pub fn key_checks_orphans(child: &Column, parents: &HashSet<&str>) -> (u64, u64) {
    // Count the rows - Purpose: Nulls are not orphans
    let rows = child.column_present().filter(|value| !parents.contains(value)).count() as u64;
    // Count the values - Purpose: Distinct broken keys
    let values = child.values.iter().filter(|value| !parents.contains(value.as_ref())).count() as u64;
    // Return both - Purpose: Hand them back
    (rows, values)
}

// Define a function called key_checks_join_rows with a child and a parent column - Purpose: Count the rows an inner join would yield
fn key_checks_join_rows(child: &Column, parent: &Column) -> u64 {
    // Count parent rows per key - Purpose: A key may repeat in the parent
    let mut counts: HashMap<&str, u64> = HashMap::new();
    // Loop block: add each parent value - Purpose: Count it
    for value in parent.column_present() { *counts.entry(value).or_insert(0) += 1; }
    // Add up over the child rows - Purpose: Each child row joins to that many rows
    child.column_present().map(|value| counts.get(value).copied().unwrap_or(0)).sum()
}

// Define a function called key_checks_change_ratio with two counts - Purpose: Size of the change relative to the original
pub fn key_checks_change_ratio(original: u64, masked: u64) -> f64 {
    // Conditional block: nothing before - Purpose: Any new amount is unbounded
    if original == 0 { return if masked == 0 { 0.0 } else { f64::INFINITY }; }
    // Divide the difference by the original - Purpose: A share
    original.abs_diff(masked) as f64 / original as f64
}

// Define a function called key_checks_check_domain with a domain, the tables and tolerances - Purpose: Check the mapping, orphans and joins of one kind of key
pub fn key_checks_check_domain(domain: &Domain, sides: &BTreeMap<String, Side>, tolerances: &KeyPolicy, findings: &mut Vec<Finding>) -> DomainReport {
    // Define the finder - Purpose: A member whose column exists on both sides
    let columns = |member: &Member| -> Option<(&Side, &Column, &Column)> {
        // Find the table - Purpose: Names were verified earlier
        let side = sides.get(&member.table)?;
        // Return both columns - Purpose: A removed column is reported elsewhere
        Some((side, side.original.table_column(&member.column)?, side.masked.table_column(&member.column)?))
    };
    // Define the finding builder - Purpose: Every finding of this function names the domain
    let finding = |code: &'static str, member: Option<&Member>, count: u64, message: String| Finding { code, table: member.map(|found| found.table.clone()), column: member.map(|found| found.column.clone()), domain: Some(domain.name.clone()), count: Some(count), message, ..Finding::default() };
    // Create the two directions of the mapping - Purpose: Original to masked and back
    let (mut forward, mut backward): (Mapping, Mapping) = (HashMap::new(), HashMap::new());
    // Create the other tallies - Purpose: Null changes, keys seen and unpaired differences
    let (mut null_changes, mut originals, mut masks, mut frequency_changes): (u64, HashSet<&str>, HashSet<&str>, Vec<&Member>) = (0, HashSet::new(), HashSet::new(), Vec::new());
    // Loop block: walk each member column - Purpose: One mapping across all of them
    for member in domain.keys_file_members() {
        // Skip missing columns - Purpose: Already reported
        let Some((side, original, masked)) = columns(member) else { continue };
        // Gather the keys - Purpose: For the distinct counts
        originals.extend(original.values.iter().map(|value| value.as_ref()));
        // Gather the masked keys - Purpose: For the distinct counts
        masks.extend(masked.values.iter().map(|value| value.as_ref()));
        // Conditional block: paired or not - Purpose: Pairs show the mapping itself
        match &side.pairs {
            // Arm for paired rows - Purpose: Record each mapping
            Some(pairs) => for &(row, other) in pairs {
                // Choose by presence - Purpose: A key may vanish or appear
                match (original.column_value(row), masked.column_value(other)) {
                    // Arm for two keys - Purpose: Record both directions
                    (Some(before), Some(after)) => { forward.entry(before).or_default().insert(after); backward.entry(after).or_default().insert(before); }
                    // Arm for two nulls - Purpose: Unchanged
                    (None, None) => {}
                    // Arm for one null - Purpose: Count the change
                    _ => null_changes += 1,
                }
            },
            // Arm for unpaired rows - Purpose: Compare how often keys occur
            None => if key_checks_frequencies(original) != key_checks_frequencies(masked) { frequency_changes.push(member); },
        }
    }
    // Count the split keys - Purpose: One original with several masked
    let split = forward.values().filter(|targets| targets.len() > 1).count() as u64;
    // Count the collided keys - Purpose: One masked with several originals
    let collided = backward.values().filter(|sources| sources.len() > 1).count() as u64;
    // Conditional block: report splits - Purpose: Joins lose rows
    if split > 0 { findings.push(finding("key_split", None, split, format!("key domain {}: original keys that map to more than one masked key: {split}", domain.name))); }
    // Conditional block: report collisions - Purpose: Joins gain false rows
    if collided > 0 { findings.push(finding("key_collision", None, collided, format!("key domain {}: masked keys that come from more than one original key: {collided}", domain.name))); }
    // Conditional block: report null changes - Purpose: Links vanish or appear
    if null_changes > 0 { findings.push(finding("key_null_changed", None, null_changes, format!("key domain {}: key cells that changed between null and a value: {null_changes}", domain.name))); }
    // Loop block: report frequency changes - Purpose: Per unpaired column
    for member in frequency_changes { findings.push(finding("key_frequency_changed", Some(member), 1, format!("key domain {}: {}.{} occurs with different counts per key", domain.name, member.table, member.column))); }
    // Create the relation list - Purpose: One per child
    let mut relations = Vec::new();
    // Conditional block: relations need a parent with its column - Purpose: Otherwise only the mapping is checked
    if let Some((_, parent_original, parent_masked)) = domain.parent.as_ref().and_then(&columns) {
        // Collect the original parent keys - Purpose: Membership test
        let before: HashSet<&str> = parent_original.values.iter().map(|value| value.as_ref()).collect();
        // Collect the masked parent keys - Purpose: Membership test
        let after: HashSet<&str> = parent_masked.values.iter().map(|value| value.as_ref()).collect();
        // Loop block: check each child - Purpose: Orphans and join rows
        for member in &domain.children {
            // Skip missing columns - Purpose: Already reported
            let Some((side, original, masked)) = columns(member) else { continue };
            // Count orphans on both sides - Purpose: Before and after
            let (original_orphans, masked_orphans) = (key_checks_orphans(original, &before).0, key_checks_orphans(masked, &after).0);
            // Count the new orphans - Purpose: Exactly when rows are paired
            let new_orphans = match &side.pairs {
                // Arm for paired rows - Purpose: Linked before and not linked now
                Some(pairs) => pairs.iter().filter(|(row, other)| original.column_value(*row).is_some_and(|value| before.contains(value)) && masked.column_value(*other).is_some_and(|value| !after.contains(value))).count() as u64,
                // Arm for unpaired rows - Purpose: The increase
                None => masked_orphans.saturating_sub(original_orphans),
            };
            // Count the join rows - Purpose: Before and after
            let (original_join, masked_join) = (key_checks_join_rows(original, parent_original), key_checks_join_rows(masked, parent_masked));
            // Conditional block: too many new orphans - Purpose: Report them
            if new_orphans > tolerances.maximum_new_orphan_rows { findings.push(Finding { allowed: Some(tolerances.maximum_new_orphan_rows as f64), ..finding("orphans_created", Some(member), new_orphans, format!("{}.{}: rows that lost their parent: {new_orphans}", member.table, member.column)) }); }
            // Measure the join change - Purpose: Rows lost or gained in a join
            let change = key_checks_change_ratio(original_join, masked_join);
            // Conditional block: beyond tolerance - Purpose: Report it
            if change > tolerances.maximum_join_row_count_change_ratio + 1e-12 { findings.push(Finding { observed: Some(change).filter(|number| number.is_finite()), allowed: Some(tolerances.maximum_join_row_count_change_ratio), ..finding("join_row_count_changed", Some(member), original_join.abs_diff(masked_join), format!("{}.{}: a join yields {masked_join} rows instead of {original_join}", member.table, member.column)) }); }
            // Add the relation - Purpose: Counts for the report
            relations.push(RelationReport { child_table: member.table.clone(), child_column: member.column.clone(), original_orphan_rows: original_orphans, masked_orphan_rows: masked_orphans, new_orphan_rows: new_orphans, original_join_rows: original_join, masked_join_rows: masked_join });
        }
    }
    // Return the domain report - Purpose: Counts only
    DomainReport { name: domain.name.clone(), original_distinct_keys: originals.len() as u64, masked_distinct_keys: masks.len() as u64, split_keys: split, collided_keys: collided, null_changes, relations }
}
