//! `GET /tags`, `POST /tags` e `PATCH /tags/{id}`: as tags do dono e os
//! pedidos de criar e renomear.

use daidalos_core::library::TagName;
use serde::{Deserialize, Serialize};

use crate::library::TagId;

/// Uma tag do dono e em quantos mapas vivos ela está.
///
/// # Examples
///
/// ```
/// use daidalos_api::library::TagId;
/// use daidalos_api::tags::TagSummary;
/// use daidalos_core::library::TagName;
///
/// let tag = TagSummary { id: TagId::new("t-1"), name: TagName::new("Masmorra")?, map_count: 4 };
/// assert_eq!(tag.map_count, 4);
/// # Ok::<(), daidalos_core::library::TagNameError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TagSummary {
    /// Id da tag.
    pub id: TagId,
    /// Nome da tag.
    pub name: TagName,
    /// Mapas vivos marcados com ela.
    pub map_count: u32,
}

/// Resposta do `GET /tags`: todas as tags do dono.
///
/// # Examples
///
/// ```
/// use daidalos_api::tags::TagListResponse;
///
/// assert!(TagListResponse { tags: Vec::new() }.tags.is_empty());
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TagListResponse {
    /// As tags, em qualquer ordem.
    pub tags: Vec<TagSummary>,
}

/// Corpo do `POST /tags`.
///
/// # Examples
///
/// ```
/// use daidalos_api::tags::CreateTagRequest;
///
/// let request: CreateTagRequest = serde_json::from_str(r#"{"name":"Cidade"}"#)?;
/// assert_eq!(request.name.as_str(), "Cidade");
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateTagRequest {
    /// Nome da tag nova.
    pub name: TagName,
}

/// Corpo do `PATCH /tags/{id}`.
///
/// # Examples
///
/// ```
/// use daidalos_api::tags::RenameTagRequest;
///
/// assert!(serde_json::from_str::<RenameTagRequest>(r#"{"name":""}"#).is_err());
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RenameTagRequest {
    /// O nome novo.
    pub name: TagName,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_tag_refuses_name_over_40_chars() {
        let json = format!(r#"{{"name":"{}"}}"#, "t".repeat(41));
        let message = serde_json::from_str::<CreateTagRequest>(&json)
            .unwrap_err()
            .to_string();
        assert!(message.contains("got 41"), "{message}");
    }
}
