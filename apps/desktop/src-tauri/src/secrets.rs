//! Secrets live in the OS credential store (Windows Credential Manager), never in the settings file.

const SERVICE: &str = "luma";
pub const GOVEE_KEY: &str = "govee-api-key";

/// Credential name for a Lepro account's password.
pub fn lepro_password(account: &str) -> String {
    format!("lepro-password:{account}")
}

/// The stored secret, or None if there is none or the store can't be read.
pub fn get(name: &str) -> Option<String> {
    keyring::Entry::new(SERVICE, name).ok()?.get_password().ok()
}

/// Stores a secret; an empty value deletes it.
pub fn set(name: &str, value: &str) -> Result<(), String> {
    let entry = keyring::Entry::new(SERVICE, name).map_err(|e| format!("credential store: {e}"))?;
    if value.is_empty() {
        return match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(format!("credential store: {e}")),
        };
    }
    entry.set_password(value).map_err(|e| format!("credential store: {e}"))
}
