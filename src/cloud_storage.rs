// Import the error helpers - Purpose: Map failures to exit code three
use crate::error_model::{error_model_input, error_model_location, DiffError, Outcome};
// Import the location parser - Purpose: Split addresses into parts
use crate::location::{location_parse, LocationPlatform, ParsedLocation};
// Import the local adapter and the trait - Purpose: Local paths behave exactly as in the default build
use crate::storage_adapter::{LocalStorage, StorageAdapter};
// Import the object store pieces - Purpose: One open source interface for all three platforms
use object_store::{path::Path as ObjectPath, ObjectStore, ObjectStoreExt};
// Import the shared pointer - Purpose: Stores are shared
use std::sync::Arc;

// Define the trait called CloudStoreFactory - Purpose: The seam where tests replace the real platforms
pub trait CloudStoreFactory {
    // Declare opening a store - Purpose: A store for the container of an address
    fn cloud_storage_open_store(&self, location: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>>;
}

// Define the structure called EnvironmentStoreFactory - Purpose: Real stores configured by the standard variables
pub struct EnvironmentStoreFactory;

// Implement the real factory - Purpose: One builder per platform
impl CloudStoreFactory for EnvironmentStoreFactory {
    // Define opening - Purpose: Choose by platform
    fn cloud_storage_open_store(&self, location: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>> {
        // Build by platform - Purpose: Credentials come from the environment
        let store: Result<Arc<dyn ObjectStore>, object_store::Error> = match location.platform {
            // Arm for Google Cloud - Purpose: gs addresses
            LocationPlatform::GoogleCloud => cloud_storage_google_builder().with_bucket_name(&location.container).build().map(|store| Arc::new(store) as Arc<dyn ObjectStore>),
            // Arm for Amazon - Purpose: s3 addresses
            LocationPlatform::AmazonWebServices => object_store::aws::AmazonS3Builder::from_env().with_bucket_name(&location.container).build().map(|store| Arc::new(store) as Arc<dyn ObjectStore>),
            // Arm for Azure - Purpose: abfss addresses name the account
            LocationPlatform::MicrosoftAzure => object_store::azure::MicrosoftAzureBuilder::from_env().with_account(&location.account).with_container_name(&location.container).build().map(|store| Arc::new(store) as Arc<dyn ObjectStore>),
            // Arm for local paths - Purpose: They never reach a factory
            LocationPlatform::Local => return Err(error_model_location("a local path has no cloud store")),
        };
        // Return the store or a safe message - Purpose: Builder errors may carry settings
        store.map_err(|_| error_model_location(format!("the store for {} could not be set up; check the standard credentials and settings", location.container)))
    }
}

// Define a function called cloud_storage_google_builder - Purpose: Honour the standard emulator variable, which the store library ignores
fn cloud_storage_google_builder() -> object_store::gcp::GoogleCloudStorageBuilder {
    // Start from the environment - Purpose: Standard credentials
    let builder = object_store::gcp::GoogleCloudStorageBuilder::from_env();
    // Read the emulator variable - Purpose: Empty means the real service
    let host = std::env::var("STORAGE_EMULATOR_HOST").unwrap_or_default();
    // Conditional block: no emulator - Purpose: Use the builder unchanged
    if host.trim().is_empty() { return builder; }
    // Form the address - Purpose: Add the scheme when missing
    let base = if host.contains("://") { host.trim().to_string() } else { format!("http://{}", host.trim()) };
    // Make a placeholder credential - Purpose: The emulator checks nothing and no real secret may be sent to it
    let placeholder = Arc::new(object_store::StaticCredentialProvider::new(object_store::gcp::GcpCredential { bearer: "local-emulator-placeholder".to_string() }));
    // Point at the emulator - Purpose: Unsigned requests only
    builder.with_base_url(&base).with_skip_signature(true).with_credentials(placeholder)
}

// Define a function called cloud_storage_fail with a verb, an address and a store error - Purpose: Say what went wrong without copying the error text, which could carry tokens
fn cloud_storage_fail(verb: &str, location: &str, error: &object_store::Error) -> DiffError {
    // Choose the reason - Purpose: Three plain reasons
    let reason = match error {
        // Arm for missing objects - Purpose: The common case
        object_store::Error::NotFound { .. } => "the object was not found",
        // Arm for refused access - Purpose: Check credentials
        object_store::Error::PermissionDenied { .. } | object_store::Error::Unauthenticated { .. } => "access was denied or credentials are missing",
        // Arm for the rest - Purpose: Unreachable or odd
        _ => "the store could not be reached or refused the request",
    };
    // Return the error - Purpose: Exit code three
    error_model_location(format!("cannot {verb} {location}: {reason}"))
}

// Define the structure called CloudStorage - Purpose: Serves local paths and the three cloud forms
pub struct CloudStorage {
    // Field holding the factory - Purpose: Where stores come from
    factory: Box<dyn CloudStoreFactory>,
    // Field holding the runtime - Purpose: Makes the asynchronous store calls wait
    runtime: tokio::runtime::Runtime,
}

// Implement the constructor and helpers - Purpose: Keep the trait implementation short
impl CloudStorage {
    // Define a function called cloud_storage_new with a factory - Purpose: Build the adapter
    pub fn cloud_storage_new(factory: Box<dyn CloudStoreFactory>) -> Outcome<CloudStorage> {
        // Build the runtime - Purpose: One thread is enough
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|_| error_model_location("the runtime for cloud storage could not be started"))?;
        // Return the adapter - Purpose: Hand it to the caller
        Ok(CloudStorage { factory, runtime })
    }

    // Define a function called cloud_storage_target with a parsed address - Purpose: The store and object path for one address
    fn cloud_storage_target(&self, parsed: &ParsedLocation, location: &str) -> Outcome<(Arc<dyn ObjectStore>, ObjectPath)> {
        // Parse the path - Purpose: The store refuses odd characters
        let path = ObjectPath::parse(&parsed.path).map_err(|_| error_model_location(format!("the location {location} has a path the store cannot accept")))?;
        // Return both - Purpose: Ready for a request
        Ok((self.factory.cloud_storage_open_store(parsed)?, path))
    }
}

// Implement the adapter - Purpose: One door for every location form
impl StorageAdapter for CloudStorage {
    // Define opening - Purpose: Download one object after checking its size
    fn storage_adapter_open(&self, location: &str, maximum_bytes: u64) -> Outcome<Box<dyn std::io::BufRead>> {
        // Parse the address - Purpose: Learn the platform
        let parsed = location_parse(location)?;
        // Conditional block: local paths - Purpose: Unchanged behaviour
        if parsed.platform == LocationPlatform::Local { return LocalStorage.storage_adapter_open(location, maximum_bytes); }
        // Find the store and path - Purpose: Prepare the request
        let (store, path) = self.cloud_storage_target(&parsed, location)?;
        // Send the request - Purpose: The answer carries the size before the body
        let answer = self.runtime.block_on(store.get(&path)).map_err(|error| cloud_storage_fail("read", location, &error))?;
        // Conditional block: an oversize object - Purpose: Refuse before downloading the body
        if answer.meta.size > maximum_bytes { return Err(error_model_input(format!("{location} is larger than the limit of {maximum_bytes} bytes"))); }
        // Download the body - Purpose: The object is read whole
        let bytes = self.runtime.block_on(answer.bytes()).map_err(|error| cloud_storage_fail("read", location, &error))?;
        // Return a stream over it - Purpose: The same shape as a local file
        Ok(Box::new(std::io::Cursor::new(bytes.to_vec())))
    }
    // Define writing - Purpose: Store the report as one object
    fn storage_adapter_write_bytes(&self, location: &str, bytes: &[u8]) -> Outcome<()> {
        // Parse the address - Purpose: Learn the platform
        let parsed = location_parse(location)?;
        // Conditional block: local paths - Purpose: Unchanged behaviour
        if parsed.platform == LocationPlatform::Local { return LocalStorage.storage_adapter_write_bytes(location, bytes); }
        // Find the store and path - Purpose: Prepare the request
        let (store, path) = self.cloud_storage_target(&parsed, location)?;
        // Put the bytes - Purpose: Map failures to exit code three
        self.runtime.block_on(store.put(&path, bytes.to_vec().into())).map(|_| ()).map_err(|error| cloud_storage_fail("write", location, &error))
    }
}
