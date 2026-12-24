// Import the deserialization traits - Purpose: Walk a document without building it
use serde::de::{DeserializeSeed, Deserializer, MapAccess, SeqAccess, Visitor};
// Import the set type - Purpose: Remember the keys of each object
use std::collections::HashSet;

// Define the structure called RepeatedKeyWalker - Purpose: Visit every value and record the first repeated key
struct RepeatedKeyWalker<'a>(&'a mut Option<String>);

// Implement the seed - Purpose: Let the walker recurse into nested values
impl<'de> DeserializeSeed<'de> for RepeatedKeyWalker<'_> {
    // Name the produced value - Purpose: Nothing is built
    type Value = ();
    // Define deserialization - Purpose: Accept any JSON value
    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> { deserializer.deserialize_any(self) }
}

// Implement the visitor - Purpose: One method per JSON shape
impl<'de> Visitor<'de> for RepeatedKeyWalker<'_> {
    // Name the produced value - Purpose: Nothing is built
    type Value = ();
    // Define the expectation text - Purpose: Required by the trait
    fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result { formatter.write_str("a JSON value") }
    // Accept booleans - Purpose: They hold no keys
    fn visit_bool<E>(self, _value: bool) -> Result<(), E> { Ok(()) }
    // Accept signed numbers - Purpose: They hold no keys
    fn visit_i64<E>(self, _value: i64) -> Result<(), E> { Ok(()) }
    // Accept unsigned numbers - Purpose: They hold no keys
    fn visit_u64<E>(self, _value: u64) -> Result<(), E> { Ok(()) }
    // Accept decimal numbers - Purpose: They hold no keys
    fn visit_f64<E>(self, _value: f64) -> Result<(), E> { Ok(()) }
    // Accept text - Purpose: It holds no keys
    fn visit_str<E>(self, _value: &str) -> Result<(), E> { Ok(()) }
    // Accept null - Purpose: It holds no keys
    fn visit_unit<E>(self) -> Result<(), E> { Ok(()) }
    // Walk a list - Purpose: Objects may be nested inside lists
    fn visit_seq<A: SeqAccess<'de>>(self, mut sequence: A) -> Result<(), A::Error> {
        // Loop block: visit each item - Purpose: Check nested objects
        while sequence.next_element_seed(RepeatedKeyWalker(self.0))?.is_some() {}
        // Return success - Purpose: The list is done
        Ok(())
    }
    // Walk an object - Purpose: Compare every key with the earlier ones
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        // Create the key set - Purpose: One set per object
        let mut seen = HashSet::new();
        // Loop block: visit each member - Purpose: Record repeats and recurse
        while let Some(key) = map.next_key::<String>()? {
            // Conditional block: a key seen before - Purpose: Remember the first repeat only
            if !seen.insert(key.clone()) && self.0.is_none() { *self.0 = Some(key); }
            // Walk the value - Purpose: Check nested objects
            map.next_value_seed(RepeatedKeyWalker(self.0))?;
        }
        // Return success - Purpose: The object is done
        Ok(())
    }
}

// Define the enumeration called StrictFailure - Purpose: Tell a repeated key from broken text
pub enum StrictFailure {
    // Variant for a repeated key - Purpose: A schema error that names the key to the caller
    RepeatedKey(String),
    // Variant for text that is not JSON - Purpose: The parser message is dropped because it may quote data
    NotJson,
}

// Define a function called strict_json_parse with bytes - Purpose: Parse JSON and refuse repeated keys
pub fn strict_json_parse(bytes: &[u8]) -> Result<serde_json::Value, StrictFailure> {
    // Create the slot - Purpose: The walker records a repeat here
    let mut repeated = None;
    // Create the parser - Purpose: Walk the whole document once
    let mut deserializer = serde_json::Deserializer::from_slice(bytes);
    // Walk the document - Purpose: Find repeats
    let walked = RepeatedKeyWalker(&mut repeated).deserialize(&mut deserializer).and_then(|()| deserializer.end());
    // Conditional block: broken text - Purpose: Report it as not JSON
    if walked.is_err() { return Err(StrictFailure::NotJson); }
    // Conditional block: a repeat was seen - Purpose: Refuse the document
    if let Some(key) = repeated { return Err(StrictFailure::RepeatedKey(key)); }
    // Build the value - Purpose: The document is safe to use
    serde_json::from_slice(bytes).map_err(|_| StrictFailure::NotJson)
}

// Define a function called strict_json_explain with a parser error - Purpose: Keep field names and drop anything that could quote file content
pub fn strict_json_explain(error: &serde_json::Error) -> String {
    // Take the message - Purpose: Look at how it starts
    let message = error.to_string();
    // Conditional block: field name problems are safe and useful - Purpose: Help with spelling mistakes
    if message.starts_with("unknown field") || message.starts_with("missing field") { return message; }
    // Say only that a value is wrong - Purpose: The parser text may quote it
    "a value has the wrong type".to_string()
}
