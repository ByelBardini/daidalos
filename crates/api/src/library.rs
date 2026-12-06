//! O que mapas, pastas, tags e lixeira compartilham: a data em milissegundos
//! Unix, os ids e o corpo de todo erro da biblioteca.

use serde::{Deserialize, Serialize};

/// Um instante como milissegundos desde a época Unix (UTC). O crate não
/// depende de `time`: o app só compara e formata.
///
/// # Examples
///
/// ```
/// use daidalos_api::library::UnixMillis;
///
/// let earlier = UnixMillis::new(1_000);
/// assert!(earlier < UnixMillis::new(2_000));
/// assert_eq!(earlier.get(), 1_000);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct UnixMillis(i64);

impl UnixMillis {
    /// Embrulha os milissegundos.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_api::library::UnixMillis;
    ///
    /// assert_eq!(UnixMillis::new(-5).get(), -5);
    /// ```
    #[must_use]
    pub const fn new(millis: i64) -> Self {
        Self(millis)
    }

    /// Os milissegundos desde a época Unix.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_api::library::UnixMillis;
    ///
    /// assert_eq!(UnixMillis::new(42).get(), 42);
    /// ```
    #[must_use]
    pub const fn get(self) -> i64 {
        self.0
    }
}

/// Um newtype de texto para id: o crate não depende de `uuid`, e o server
/// converte na borda (id malformado responde como não encontrado).
macro_rules! text_id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            /// Embrulha o texto do id.
            #[must_use]
            pub fn new(id: impl Into<String>) -> Self {
                Self(id.into())
            }

            /// O id como texto.
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str(&self.0)
            }
        }
    };
}

text_id! {
    /// Id de um mapa.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_api::library::MapId;
    ///
    /// assert_eq!(MapId::new("m-1").as_str(), "m-1");
    /// ```
    MapId
}

text_id! {
    /// Id de uma pasta.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_api::library::FolderId;
    ///
    /// assert_eq!(FolderId::new("f-1").to_string(), "f-1");
    /// ```
    FolderId
}

text_id! {
    /// Id de uma tag.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_api::library::TagId;
    ///
    /// assert_eq!(TagId::new("t-1").as_str(), "t-1");
    /// ```
    TagId
}

/// O motivo de um erro da biblioteca; serializa em `SCREAMING_SNAKE_CASE`.
///
/// # Examples
///
/// ```
/// use daidalos_api::library::LibraryErrorCode;
///
/// assert_ne!(LibraryErrorCode::NotFound, LibraryErrorCode::DocVersionConflict);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum LibraryErrorCode {
    /// O corpo ou a query não têm a forma ou as faixas do tipo.
    InvalidBody,
    /// O item não existe ou é de outro dono.
    NotFound,
    /// O `doc_version` enviado não é o atual.
    DocVersionConflict,
    /// O documento passa do teto do corpo (`MAX_MAP_DOCUMENT_BYTES`).
    DocumentTooLarge,
    /// Mover a pasta para ela mesma ou para uma descendente.
    FolderIntoItself,
    /// Mover ou criar a pasta passaria do limite de níveis.
    FolderTooDeep,
    /// Já existe uma tag com esse nome (sem diferenciar maiúscula).
    TagExists,
    /// O mapa passaria do limite de tags.
    TooManyTags,
    /// Falha do servidor.
    Unexpected,
}

/// Corpo de todo erro da biblioteca: só o código, sem mensagem livre.
///
/// # Examples
///
/// ```
/// use daidalos_api::library::{LibraryErrorBody, LibraryErrorCode};
///
/// let body = LibraryErrorBody { code: LibraryErrorCode::NotFound };
/// assert_eq!(body.code, LibraryErrorCode::NotFound);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LibraryErrorBody {
    /// O motivo.
    pub code: LibraryErrorCode,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_error_body_is_screaming_snake_case() {
        let body = LibraryErrorBody {
            code: LibraryErrorCode::DocVersionConflict,
        };
        let json = serde_json::to_string(&body).unwrap();
        assert_eq!(json, r#"{"code":"DOC_VERSION_CONFLICT"}"#);
        assert_eq!(
            serde_json::from_str::<LibraryErrorBody>(&json).unwrap(),
            body
        );
    }

    #[test]
    fn document_too_large_is_screaming_snake_case() {
        let json = serde_json::to_string(&LibraryErrorCode::DocumentTooLarge).unwrap();
        assert_eq!(json, r#""DOCUMENT_TOO_LARGE""#);
    }

    #[test]
    fn library_error_body_refuses_a_message_field() {
        let refused =
            serde_json::from_str::<LibraryErrorBody>(r#"{"code":"NOT_FOUND","message":"x"}"#);
        let message = refused.unwrap_err().to_string();
        assert!(message.contains("unknown field `message`"), "{message}");
    }

    #[test]
    fn ids_and_millis_are_bare_json_values() {
        assert_eq!(
            serde_json::to_string(&MapId::new("m-1")).unwrap(),
            r#""m-1""#
        );
        assert_eq!(serde_json::to_string(&UnixMillis::new(7)).unwrap(), "7");
        let parsed: FolderId = serde_json::from_str(r#""f-9""#).unwrap();
        assert_eq!(parsed, FolderId::new("f-9"));
    }
}
