//! Os parâmetros das ferramentas da biblioteca, como o modelo os escreve.

use rmcp::schemars::JsonSchema;
use serde::Deserialize;

/// A ordem da lista.
#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(rename_all = "lowercase")]
pub(in crate::mcp) enum SortOrder {
    Edited,
    Name,
    Created,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub(in crate::mcp) struct ListMaps {
    /// "root" or a folder id.
    pub(super) folder_id: Option<String>,
    /// A tag name.
    pub(super) tag: Option<String>,
    /// Part of a map name.
    pub(super) search: Option<String>,
    /// Default: edited (most recent first).
    pub(super) sort: Option<SortOrder>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub(in crate::mcp) struct CreateMap {
    /// The map name.
    pub(super) name: String,
    /// "root" (default) or a folder id.
    pub(super) folder_id: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub(in crate::mcp) struct UpdateMap {
    /// The map to change.
    pub(super) map_id: String,
    /// New name.
    pub(super) name: Option<String>,
    /// Move to "root" or to a folder id.
    pub(super) folder_id: Option<String>,
    /// Copy the map first.
    #[serde(default)]
    pub(super) duplicate: bool,
    /// The full list of tag names the map ends up with.
    pub(super) tags: Option<Vec<String>>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub(in crate::mcp) struct SaveFolder {
    /// Absent creates a folder.
    pub(super) folder_id: Option<String>,
    /// The folder name.
    pub(super) name: Option<String>,
    /// "root" or a folder id.
    pub(super) parent_id: Option<String>,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(rename_all = "lowercase")]
pub(in crate::mcp) enum ItemKind {
    Map,
    Folder,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub(in crate::mcp) struct ItemRef {
    pub(super) kind: ItemKind,
    pub(super) id: String,
}

impl ItemRef {
    /// Como o item é citado num erro.
    pub(super) fn subject(&self) -> String {
        let kind = match self.kind {
            ItemKind::Map => "map",
            ItemKind::Folder => "folder",
        };
        format!("{kind} {:?}", self.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_item_is_cited_by_kind_and_id() {
        let item: ItemRef = serde_json::from_str(r#"{"kind":"folder","id":"f-1"}"#).unwrap();
        assert_eq!(item.subject(), r#"folder "f-1""#);
    }
}
