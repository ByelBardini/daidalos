//! `GET /folders`, `POST /folders` e `PATCH /folders/{id}`: as pastas do dono
//! e os pedidos de criar, renomear e mover.

use std::fmt;

use daidalos_core::library::FolderName;
use serde::{Deserialize, Deserializer, Serialize};

use crate::library::FolderId;

/// Uma pasta viva, com quantos mapas e subpastas tem dentro (só o nível
/// imediato).
///
/// # Examples
///
/// ```
/// use daidalos_api::folders::FolderSummary;
/// use daidalos_api::library::FolderId;
/// use daidalos_core::library::FolderName;
///
/// let folder = FolderSummary {
///     id: FolderId::new("f-1"),
///     parent_id: None,
///     name: FolderName::new("Campanha")?,
///     map_count: 3,
///     folder_count: 0,
/// };
/// assert!(folder.parent_id.is_none());
/// # Ok::<(), daidalos_core::library::FolderNameError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FolderSummary {
    /// Id da pasta.
    pub id: FolderId,
    /// Pasta mãe; `None` = raiz.
    pub parent_id: Option<FolderId>,
    /// Nome da pasta.
    pub name: FolderName,
    /// Mapas vivos direto nesta pasta.
    pub map_count: u32,
    /// Subpastas vivas direto nesta pasta.
    pub folder_count: u32,
}

/// Resposta do `GET /folders`: todas as pastas vivas do dono de uma vez (o app
/// monta a árvore) e quantos mapas estão na raiz.
///
/// # Examples
///
/// ```
/// use daidalos_api::folders::FolderListResponse;
///
/// let response = FolderListResponse { folders: Vec::new(), root_map_count: 2 };
/// assert_eq!(response.root_map_count, 2);
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FolderListResponse {
    /// As pastas vivas, em qualquer ordem.
    pub folders: Vec<FolderSummary>,
    /// Mapas vivos fora de qualquer pasta.
    pub root_map_count: u32,
}

/// Corpo do `POST /folders`.
///
/// # Examples
///
/// ```
/// use daidalos_api::folders::CreateFolderRequest;
///
/// let request: CreateFolderRequest = serde_json::from_str(r#"{"name":" Cripta ","parent_id":null}"#)?;
/// assert_eq!(request.name.as_str(), "Cripta");
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateFolderRequest {
    /// Nome da pasta nova.
    pub name: FolderName,
    /// Onde ela nasce; `None` = raiz.
    pub parent_id: Option<FolderId>,
}

/// Corpo do `PATCH /folders/{id}`: renomeia, move ou os dois. Campo ausente
/// não muda; `"parent_id": null` move para a raiz. Pelo menos um campo.
///
/// # Examples
///
/// ```
/// use daidalos_api::folders::UpdateFolderRequest;
///
/// let to_root: UpdateFolderRequest = serde_json::from_str(r#"{"parent_id":null}"#)?;
/// assert_eq!(to_root.parent_id(), Some(None));
/// assert!(to_root.name().is_none());
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "RawUpdateFolderRequest")]
pub struct UpdateFolderRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<FolderName>,
    #[expect(
        clippy::option_option,
        reason = "ausente = não muda e null = raiz: o JSON tem três estados"
    )]
    #[serde(skip_serializing_if = "Option::is_none")]
    parent_id: Option<Option<FolderId>>,
}

impl UpdateFolderRequest {
    /// Monta o pedido; `parent_id` é `None` para não mover e `Some(None)` para
    /// mover para a raiz.
    ///
    /// # Errors
    ///
    /// [`UpdateFolderRequestError::NothingToChange`] quando os dois são `None`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_api::folders::{UpdateFolderRequest, UpdateFolderRequestError};
    ///
    /// let refused = UpdateFolderRequest::new(None, None);
    /// assert_eq!(refused, Err(UpdateFolderRequestError::NothingToChange));
    /// ```
    pub fn new(
        name: Option<FolderName>,
        parent_id: Option<Option<FolderId>>,
    ) -> Result<Self, UpdateFolderRequestError> {
        if name.is_none() && parent_id.is_none() {
            return Err(UpdateFolderRequestError::NothingToChange);
        }
        Ok(Self { name, parent_id })
    }

    /// O nome novo, quando renomeia.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_api::folders::UpdateFolderRequest;
    ///
    /// let rename: UpdateFolderRequest = serde_json::from_str(r#"{"name":"A"}"#)?;
    /// assert_eq!(rename.name().map(|name| name.as_str()), Some("A"));
    /// # Ok::<(), serde_json::Error>(())
    /// ```
    #[must_use]
    pub const fn name(&self) -> Option<&FolderName> {
        self.name.as_ref()
    }

    /// O destino, quando move: `Some(None)` = raiz.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_api::folders::UpdateFolderRequest;
    /// use daidalos_api::library::FolderId;
    ///
    /// let into: UpdateFolderRequest = serde_json::from_str(r#"{"parent_id":"f-2"}"#)?;
    /// assert_eq!(into.parent_id(), Some(Some(&FolderId::new("f-2"))));
    /// # Ok::<(), serde_json::Error>(())
    /// ```
    #[must_use]
    pub fn parent_id(&self) -> Option<Option<&FolderId>> {
        self.parent_id.as_ref().map(Option::as_ref)
    }
}

/// A forma crua do JSON, antes da regra "pelo menos um campo".
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawUpdateFolderRequest {
    #[serde(default)]
    name: Option<FolderName>,
    #[expect(
        clippy::option_option,
        reason = "ausente = não muda e null = raiz: o JSON tem três estados"
    )]
    #[serde(default, deserialize_with = "present_even_if_null")]
    parent_id: Option<Option<FolderId>>,
}

impl TryFrom<RawUpdateFolderRequest> for UpdateFolderRequest {
    type Error = UpdateFolderRequestError;

    fn try_from(raw: RawUpdateFolderRequest) -> Result<Self, Self::Error> {
        Self::new(raw.name, raw.parent_id)
    }
}

// Sem isto o serde lê `null` e ausente iguais (`None`); com `default`, só o
// campo ausente fica `None` e o `null` vira `Some(None)`.
#[expect(
    clippy::option_option,
    reason = "ausente = não muda e null = raiz: o JSON tem três estados"
)]
fn present_even_if_null<'de, D>(deserializer: D) -> Result<Option<Option<FolderId>>, D::Error>
where
    D: Deserializer<'de>,
{
    Option::<FolderId>::deserialize(deserializer).map(Some)
}

/// Por que um [`UpdateFolderRequest`] foi recusado.
///
/// # Examples
///
/// ```
/// use daidalos_api::folders::UpdateFolderRequestError;
///
/// let message = UpdateFolderRequestError::NothingToChange.to_string();
/// assert_eq!(message, "update must change name or parent_id");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateFolderRequestError {
    /// Nem `name` nem `parent_id` vieram.
    NothingToChange,
}

impl fmt::Display for UpdateFolderRequestError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NothingToChange => formatter.write_str("update must change name or parent_id"),
        }
    }
}

impl std::error::Error for UpdateFolderRequestError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_update(json: &str) -> Result<UpdateFolderRequest, serde_json::Error> {
        serde_json::from_str(json)
    }

    #[test]
    fn null_parent_moves_to_root() {
        let request = parse_update(r#"{"parent_id":null}"#).unwrap();
        assert_eq!(request.parent_id(), Some(None));
        assert_eq!(request.name(), None);
    }

    #[test]
    fn name_only_renames_without_moving() {
        let request = parse_update(r#"{"name":"A"}"#).unwrap();
        assert_eq!(request.parent_id(), None);
        assert_eq!(request.name().unwrap().as_str(), "A");
    }

    #[test]
    fn empty_update_is_refused_with_the_rule() {
        let message = parse_update("{}").unwrap_err().to_string();
        assert!(
            message.contains("update must change name or parent_id"),
            "{message}"
        );
    }

    #[test]
    fn update_refuses_unknown_field() {
        let message = parse_update(r#"{"name":"A","color":"red"}"#)
            .unwrap_err()
            .to_string();
        assert!(message.contains("unknown field `color`"), "{message}");
    }

    #[test]
    fn update_serializes_only_what_changes_and_reads_back() {
        let to_root = UpdateFolderRequest::new(None, Some(None)).unwrap();
        let json = serde_json::to_string(&to_root).unwrap();
        assert_eq!(json, r#"{"parent_id":null}"#);
        assert_eq!(parse_update(&json).unwrap(), to_root);
    }

    #[test]
    fn create_refuses_blank_name() {
        let refused =
            serde_json::from_str::<CreateFolderRequest>(r#"{"name":"  ","parent_id":null}"#);
        let message = refused.unwrap_err().to_string();
        assert!(message.contains("got 0"), "{message}");
    }
}
