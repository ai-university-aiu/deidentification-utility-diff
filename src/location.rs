// Import the error helpers - Purpose: A malformed address is a location error
use crate::error_model::{error_model_location, Outcome};

// Allow comparing and printing - Purpose: Tests check the parts
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// Define the enumeration called LocationPlatform - Purpose: The four places a file can live
pub enum LocationPlatform {
    // Variant for a plain file path - Purpose: The open source baseline
    Local,
    // Variant for gs addresses - Purpose: Google Cloud
    GoogleCloud,
    // Variant for s3 addresses - Purpose: Amazon Web Services
    AmazonWebServices,
    // Variant for abfss addresses - Purpose: Microsoft Azure
    MicrosoftAzure,
}

// Allow comparing and printing - Purpose: Tests check the parts
#[derive(Debug, Clone, PartialEq, Eq)]
// Define the structure called ParsedLocation - Purpose: The parts of one address
pub struct ParsedLocation {
    // Field holding the platform - Purpose: Selects the store
    pub platform: LocationPlatform,
    // Field holding the bucket or container - Purpose: Empty for local paths
    pub container: String,
    // Field holding the Azure account - Purpose: Empty elsewhere
    pub account: String,
    // Field holding the object path or file path - Purpose: What to read
    pub path: String,
}

// Define a function called location_parse with the address text - Purpose: Split an address into its parts
pub fn location_parse(text: &str) -> Outcome<ParsedLocation> {
    // Conditional block: no scheme means a local path - Purpose: The baseline needs no parsing
    let Some((scheme, rest)) = text.split_once("://") else {
        // Return a local location - Purpose: The whole text is the path
        return Ok(ParsedLocation { platform: LocationPlatform::Local, container: String::new(), account: String::new(), path: text.to_string() });
    };
    // Choose the platform - Purpose: Only three schemes are known
    let platform = match scheme { "gs" => LocationPlatform::GoogleCloud, "s3" => LocationPlatform::AmazonWebServices, "abfss" => LocationPlatform::MicrosoftAzure, _ => return Err(error_model_location(format!("unknown address scheme in {text}"))) };
    // Split the authority from the path - Purpose: The first part names the container
    let (authority, path) = rest.split_once('/').ok_or_else(|| error_model_location(format!("the address {text} names no object")))?;
    // Conditional block: Azure puts the account after the at sign - Purpose: Follow the abfss form
    let (container, account) = if platform == LocationPlatform::MicrosoftAzure {
        // Split at the at sign - Purpose: Container first, host second
        let (container, host) = authority.split_once('@').ok_or_else(|| error_model_location(format!("the address {text} must have the form abfss://container@account.dfs.core.windows.net/path")))?;
        // Take the account from the host - Purpose: The label before the first dot
        (container, host.split('.').next().unwrap_or(""))
    // Otherwise the platform is not Azure - Purpose: Only the bucket is named
    } else {
        // Use the whole authority - Purpose: Google and Amazon name only a bucket
        (authority, "")
    };
    // Conditional block: nothing may be empty - Purpose: Refuse half addresses
    if container.is_empty() || path.is_empty() || (platform == LocationPlatform::MicrosoftAzure && account.is_empty()) { return Err(error_model_location(format!("the address {text} is incomplete"))); }
    // Return the parts - Purpose: Hand them to the adapter
    Ok(ParsedLocation { platform, container: container.to_string(), account: account.to_string(), path: path.to_string() })
}
