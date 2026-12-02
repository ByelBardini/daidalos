//! [`CredentialStore`] no cofre do sistema (`keyring`, Credential Manager no Windows).

use keyring::{Entry, Error as KeyringError};

use super::{CredentialError, CredentialOperation, CredentialStore};
use crate::services::SessionToken;

const SERVICE: &str = "daidalos";
const ACCOUNT: &str = "session";

/// O token no cofre do sistema, item `daidalos` / `session`.
///
/// # Examples
///
/// ```no_run
/// use daidalos_app::services::{CredentialStore, KeyringCredentialStore};
///
/// let store = KeyringCredentialStore::open().unwrap();
/// let stored = store.load().unwrap();
/// # drop(stored);
/// ```
#[derive(Debug)]
pub struct KeyringCredentialStore {
    entry: Entry,
}

impl KeyringCredentialStore {
    /// Abre o item do token no cofre.
    ///
    /// # Errors
    ///
    /// [`CredentialError`] quando o cofre do sistema não está disponível.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use daidalos_app::services::KeyringCredentialStore;
    ///
    /// let store = KeyringCredentialStore::open();
    /// assert!(store.is_ok());
    /// ```
    pub fn open() -> Result<Self, CredentialError> {
        Self::open_account(ACCOUNT)
    }

    fn open_account(account: &str) -> Result<Self, CredentialError> {
        let entry = Entry::new(SERVICE, account)
            .map_err(|error| vault_error(CredentialOperation::Open, &error))?;
        Ok(Self { entry })
    }
}

impl CredentialStore for KeyringCredentialStore {
    fn load(&self) -> Result<Option<SessionToken>, CredentialError> {
        match self.entry.get_password() {
            Ok(token) => Ok(Some(SessionToken::new(token))),
            Err(KeyringError::NoEntry) => Ok(None),
            Err(error) => Err(vault_error(CredentialOperation::Load, &error)),
        }
    }

    fn save(&self, token: &SessionToken) -> Result<(), CredentialError> {
        self.entry
            .set_password(token.as_str())
            .map_err(|error| vault_error(CredentialOperation::Save, &error))
    }

    fn clear(&self) -> Result<(), CredentialError> {
        match self.entry.delete_credential() {
            Ok(()) | Err(KeyringError::NoEntry) => Ok(()),
            Err(error) => Err(vault_error(CredentialOperation::Clear, &error)),
        }
    }
}

fn vault_error(operation: CredentialOperation, error: &KeyringError) -> CredentialError {
    CredentialError {
        operation,
        reason: error.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Toca o cofre real (conta separada da sessão de verdade): roda à mão no Windows com
    // `cargo test -p daidalos-app keyring -- --ignored`.
    #[test]
    #[ignore = "toca o cofre real do sistema"]
    fn keyring_store_saves_loads_and_clears() {
        let store = KeyringCredentialStore::open_account("session-test").unwrap();
        store.clear().unwrap();
        assert_eq!(store.load().unwrap(), None);
        store.save(&SessionToken::new("tok123")).unwrap();
        assert_eq!(store.load().unwrap(), Some(SessionToken::new("tok123")));
        store.clear().unwrap();
        store.clear().unwrap();
        assert_eq!(store.load().unwrap(), None);
    }
}
