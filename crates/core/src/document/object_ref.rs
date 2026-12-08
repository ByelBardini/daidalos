use serde::{Deserialize, Serialize};

use super::{ContentHash, ObjectError, TextureId};

/// Identificador de um objeto do set embutido (`barril`).
///
/// # Examples
///
/// ```
/// use daidalos_core::document::ObjectAssetId;
///
/// let id = ObjectAssetId::new("mesa-redonda")?;
/// assert_eq!(id.as_str(), "mesa-redonda");
/// assert!(ObjectAssetId::new("Mesa").is_err());
/// # Ok::<(), daidalos_core::document::ObjectError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ObjectAssetId(String);

/// De onde vem a imagem de um objeto: o set embutido ou um arquivo enviado
/// pelo usuário, achado pelo hash.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{ObjectAssetId, ObjectRef};
///
/// let asset = ObjectRef::Builtin { id: ObjectAssetId::new("barril")? };
/// assert_eq!(
///     serde_json::to_string(&asset)?,
///     r#"{"kind":"builtin","id":"barril"}"#
/// );
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ObjectRef {
    /// Objeto do set embutido.
    Builtin {
        /// Id do objeto no set.
        id: ObjectAssetId,
    },
    /// Objeto importado, guardado no cache local pelo hash.
    Upload {
        /// Hash sha-256 do arquivo.
        hash: ContentHash,
    },
}

impl ObjectAssetId {
    /// Aceita 1..=40 caracteres de `a-z`, `0-9` e `-`, a regra do [`TextureId`].
    ///
    /// # Errors
    ///
    /// [`ObjectError::InvalidAssetId`] citando o texto.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::ObjectAssetId;
    ///
    /// assert!(ObjectAssetId::new("barril-2").is_ok());
    /// assert!(ObjectAssetId::new("").is_err());
    /// ```
    pub fn new(text: impl Into<String>) -> Result<Self, ObjectError> {
        let text = text.into();
        match TextureId::new(text.as_str()) {
            Ok(_) => Ok(Self(text)),
            Err(_) => Err(ObjectError::InvalidAssetId { text }),
        }
    }

    /// O id como texto.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::ObjectAssetId;
    ///
    /// assert_eq!(ObjectAssetId::new("bau")?.as_str(), "bau");
    /// # Ok::<(), daidalos_core::document::ObjectError>(())
    /// ```
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for ObjectAssetId {
    type Error = ObjectError;

    fn try_from(text: String) -> Result<Self, ObjectError> {
        Self::new(text)
    }
}

impl From<ObjectAssetId> for String {
    fn from(id: ObjectAssetId) -> Self {
        id.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asset_id_accepts_the_slug_limits_and_refuses_uppercase_and_empty() {
        assert!(ObjectAssetId::new("a".repeat(40)).is_ok());
        assert!(ObjectAssetId::new("a".repeat(41)).is_err());
        assert!(ObjectAssetId::new("").is_err());
        assert_eq!(
            ObjectAssetId::new("Barril").unwrap_err().to_string(),
            r#"object asset id must be 1..=40 chars of a-z, 0-9 or '-', got "Barril""#
        );
    }

    #[test]
    fn upload_ref_round_trips_in_json() {
        let hash = "ab".repeat(32);
        let upload = ObjectRef::Upload {
            hash: ContentHash::from_hex(&hash).unwrap(),
        };
        let json = serde_json::to_string(&upload).unwrap();
        assert_eq!(json, format!(r#"{{"kind":"upload","hash":"{hash}"}}"#));
        assert_eq!(serde_json::from_str::<ObjectRef>(&json).unwrap(), upload);
    }

    #[test]
    fn ref_with_unknown_field_kind_or_bad_id_fails_to_read() {
        for json in [
            r#"{"kind":"builtin","id":"bau","extra":1}"#,
            r#"{"kind":"url","id":"bau"}"#,
            r#"{"kind":"builtin","id":"Bau"}"#,
        ] {
            assert!(serde_json::from_str::<ObjectRef>(json).is_err(), "{json}");
        }
    }
}
