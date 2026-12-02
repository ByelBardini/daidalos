//! Onde o token da sessão mora entre aberturas do app quando "Manter conectado"
//! está marcado. O único lugar que importa `keyring` é o `keyring_store`.

use std::fmt;

use super::SessionToken;

mod keyring_store;

pub use keyring_store::KeyringCredentialStore;

/// Qual operação do cofre falhou.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CredentialOperation {
    /// Abrir o item do cofre.
    Open,
    /// Ler o token.
    Load,
    /// Gravar o token.
    Save,
    /// Apagar o token.
    Clear,
}

impl fmt::Display for CredentialOperation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::Open => "open",
            Self::Load => "load",
            Self::Save => "save",
            Self::Clear => "clear",
        };
        formatter.write_str(name)
    }
}

/// O cofre do sistema recusou a operação; o texto nunca traz o token.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("credential vault must {operation} the session token, failed: {reason}")]
pub struct CredentialError {
    /// A operação recusada.
    pub operation: CredentialOperation,
    /// O motivo dado pelo cofre.
    pub reason: String,
}

/// O cofre do token. Uma instância só, chamada de um lugar só: o `keyring`
/// não serializa chamadas concorrentes no mesmo item no Windows.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::{CredentialStore, SessionToken};
///
/// fn keep_if_remembered(store: &dyn CredentialStore, token: &SessionToken, remember: bool) {
///     if remember {
///         let _ = store.save(token);
///     }
/// }
/// # let _ = keep_if_remembered;
/// ```
pub trait CredentialStore: Send + Sync {
    /// O token guardado, ou `None` quando o cofre está vazio.
    ///
    /// # Errors
    ///
    /// [`CredentialError`] quando o cofre não responde.
    fn load(&self) -> Result<Option<SessionToken>, CredentialError>;

    /// Guarda o token, trocando o anterior.
    ///
    /// # Errors
    ///
    /// [`CredentialError`] quando o cofre recusa a gravação.
    fn save(&self, token: &SessionToken) -> Result<(), CredentialError>;

    /// Apaga o token; já vazio não é erro.
    ///
    /// # Errors
    ///
    /// [`CredentialError`] quando o cofre recusa apagar.
    fn clear(&self) -> Result<(), CredentialError>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::InMemoryCredentialStore;

    #[test]
    fn empty_store_loads_none() {
        let store = InMemoryCredentialStore::default();
        assert_eq!(store.load().unwrap(), None);
    }

    #[test]
    fn saved_token_loads_back() {
        let store = InMemoryCredentialStore::default();
        store.save(&SessionToken::new("tok123")).unwrap();
        assert_eq!(store.load().unwrap(), Some(SessionToken::new("tok123")));
    }

    #[test]
    fn clear_twice_is_ok_and_empties() {
        let store = InMemoryCredentialStore::default();
        store.save(&SessionToken::new("tok123")).unwrap();
        store.clear().unwrap();
        store.clear().unwrap();
        assert_eq!(store.load().unwrap(), None);
    }

    #[test]
    fn failing_store_refuses_every_operation() {
        let store = InMemoryCredentialStore::failing();
        let token = SessionToken::new("tok123");
        assert_eq!(
            store.load().unwrap_err().operation,
            CredentialOperation::Load
        );
        assert_eq!(
            store.save(&token).unwrap_err().operation,
            CredentialOperation::Save
        );
        assert_eq!(
            store.clear().unwrap_err().operation,
            CredentialOperation::Clear
        );
    }

    #[test]
    fn error_message_names_operation_and_reason() {
        let error = CredentialError {
            operation: CredentialOperation::Save,
            reason: String::from("access denied"),
        };
        assert_eq!(
            error.to_string(),
            "credential vault must save the session token, failed: access denied"
        );
    }
}
