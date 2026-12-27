//! The passwords of computers reached by ID that the person asked this app
//! to remember: in the system's own store of secrets (Secret Service on
//! Linux, the login keychain on macOS, the Credential Manager on Windows),
//! never in a file of ours. Every call may wait (the store may ask the
//! person to unlock it): not for the Qt thread.

use std::sync::Arc;

use keyring_core::{CredentialStore, Entry, Error};

const SERVICE: &str = "Lunaris ID access";

fn store() -> Result<Arc<CredentialStore>, Error> {
    #[cfg(target_os = "linux")]
    return Ok(zbus_secret_service_keyring_store::Store::new()?);
    #[cfg(target_os = "macos")]
    return Ok(apple_native_keyring_store::keychain::Store::new()?);
    #[cfg(target_os = "windows")]
    return Ok(windows_native_keyring_store::Store::new()?);
}

fn entry(id: &str) -> Result<Entry, Error> {
    Entry::new_in_store(&store()?, SERVICE, id)
}

/// On a thread of its own: the Linux store runs its own event loop, which
/// must not start inside another one.
fn apart<T: Send>(work: impl FnOnce() -> T + Send) -> Option<T> {
    std::thread::scope(|s| s.spawn(work).join().ok())
}

pub fn get(id: &str) -> Option<String> {
    apart(|| entry(id).and_then(|e| e.get_password()).ok())?
}

/// Whether it could be kept.
pub fn set(id: &str, password: &str) -> bool {
    match apart(|| entry(id).and_then(|e| e.set_password(password))) {
        Some(Ok(())) => true,
        Some(Err(e)) => {
            // The error names the store's trouble, never the password.
            eprintln!("The password could not be kept in the system's store: {e}");
            false
        }
        None => false,
    }
}

pub fn forget(id: &str) {
    let _ = apart(|| entry(id).and_then(|e| e.delete_credential()));
}
