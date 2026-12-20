//! Catálogo de texturas, objetos, sprites e conjuntos.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use daidalos_core::library::TagName;
use daidalos_core::render::{ContactItem, render_contact_sheet};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock};
use rmcp::schemars::JsonSchema;
use rmcp::{tool, tool_router};
use serde::Deserialize;
use serde_json::{Value, json};

use super::failure::ToolFailure;
use super::reply;
use super::server::DaidalosServer;
use crate::services::{ObjectTheme, OpeningPack};

mod lookup;

pub(in crate::mcp) use lookup::{ObjectEntry, object_entries};
use lookup::{TextureEntry, picture, texture_entries};

/// Maior número de imagens numa folha do `preview_catalog`.
const MAX_PREVIEW: usize = 120;

/// O que listar.
#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(rename_all = "snake_case")]
enum CatalogKind {
    Textures,
    Objects,
    Openings,
    ScatterSets,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(rename_all = "lowercase")]
enum Theme {
    Dungeon,
    Tavern,
    Nature,
    Camp,
    City,
}

impl From<Theme> for ObjectTheme {
    fn from(theme: Theme) -> Self {
        match theme {
            Theme::Dungeon => Self::Dungeon,
            Theme::Tavern => Self::Tavern,
            Theme::Nature => Self::Nature,
            Theme::Camp => Self::Camp,
            Theme::City => Self::City,
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub(super) struct ListCatalog {
    kind: CatalogKind,
    /// Objects only; keeps only the built-in set.
    theme: Option<Theme>,
    /// Objects only.
    tag: Option<String>,
    /// Textures and objects: a kit name.
    kit: Option<String>,
    /// Part of a name or id.
    query: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub(super) struct PreviewCatalog {
    /// 1 to 120 ids or hashes from `list_catalog` (sprite names for openings).
    ids: Vec<String>,
}

impl ListCatalog {
    /// Filtro que o tipo pedido não tem é recusado em vez de ignorado.
    fn check(&self) -> Result<(), ToolFailure> {
        let objects = matches!(self.kind, CatalogKind::Objects);
        let kits = objects || matches!(self.kind, CatalogKind::Textures);
        let wrong = (!objects && (self.theme.is_some() || self.tag.is_some()))
            || (!kits && self.kit.is_some());
        if !wrong {
            return Ok(());
        }
        Err(ToolFailure::invalid(
            "filter",
            &self.kind,
            &"expected theme and tag only for objects, kit only for objects and textures",
        ))
    }

    fn matches_text(&self, texts: &[&str]) -> bool {
        let Some(query) = &self.query else {
            return true;
        };
        let wanted = query.to_lowercase();
        texts
            .iter()
            .any(|text| text.to_lowercase().contains(&wanted))
    }

    fn matches_kit(&self, kit: Option<&str>) -> bool {
        let Some(wanted) = &self.kit else {
            return true;
        };
        kit.is_some_and(|kit| kit.to_lowercase() == wanted.trim().to_lowercase())
    }

    fn matches_object(&self, entry: &ObjectEntry, tag: Option<&str>) -> bool {
        let theme = self.theme.map(ObjectTheme::from);
        theme.is_none_or(|theme| entry.theme == Some(theme))
            && tag.is_none_or(|tag| entry.tags.iter().any(|own| own.folded() == tag))
            && self.matches_kit(entry.kit.as_deref())
            && self.matches_text(&[&entry.name, &entry.key()])
    }
}

impl DaidalosServer {
    fn listed_objects(&self, ask: &ListCatalog) -> Result<Vec<Value>, ToolFailure> {
        let tag = match &ask.tag {
            Some(text) => Some(
                TagName::new(text)
                    .map_err(|error| ToolFailure::invalid("tag", text, &error))?
                    .folded(),
            ),
            None => None,
        };
        let entries = object_entries(&self.ports)?;
        let kept = entries
            .iter()
            .filter(|entry| ask.matches_object(entry, tag.as_deref()));
        Ok(kept.map(ObjectEntry::view).collect())
    }

    fn listed_textures(&self, ask: &ListCatalog) -> Result<Vec<Value>, ToolFailure> {
        let entries = texture_entries(&self.ports)?;
        let kept = entries.iter().filter(|entry| {
            ask.matches_kit(entry.kit.as_deref()) && ask.matches_text(&[&entry.name, &entry.key()])
        });
        Ok(kept.map(TextureEntry::view).collect())
    }

    fn listed_openings(ask: &ListCatalog) -> Vec<Value> {
        let views = OpeningPack::all()
            .iter()
            .map(|sprite| json!({ "sprite": sprite, "kind": sprite.kind() }));
        views
            .filter(|view| ask.matches_text(&[view["sprite"].as_str().unwrap_or_default()]))
            .collect()
    }

    fn listed_sets(&self, ask: &ListCatalog) -> Result<Vec<Value>, ToolFailure> {
        let sets = self.ports.stores.scatter_sets.list();
        let sets = sets.map_err(|error| ToolFailure::new(error.to_string()))?;
        let kept = sets
            .iter()
            .filter(|set| ask.matches_text(&[set.name().as_str()]));
        Ok(kept.map(|set| json!(set)).collect())
    }
}

#[tool_router(router = catalog_router, vis = "pub(super)")]
impl DaidalosServer {
    #[tool(
        description = "List what can be used on maps. kind: textures (built-in and from kits), \
                       objects (built-in, imported and from kits; size is [width, height] in \
                       cells), openings (door and window sprites) or scatter_sets (saved brush \
                       sets). Entries are referred to by id (built-in) or hash."
    )]
    pub(super) async fn list_catalog(
        &self,
        Parameters(ask): Parameters<ListCatalog>,
    ) -> Result<String, ToolFailure> {
        ask.check()?;
        let (key, found) = match ask.kind {
            CatalogKind::Textures => ("textures", self.listed_textures(&ask)?),
            CatalogKind::Objects => ("objects", self.listed_objects(&ask)?),
            CatalogKind::Openings => ("openings", Self::listed_openings(&ask)),
            CatalogKind::ScatterSets => ("scatter_sets", self.listed_sets(&ask)?),
        };
        reply::json(&json!({ key: found }))
    }

    #[tool(
        description = "See catalog items as one contact sheet image: 6 columns, in the order of \
                       ids, each labelled with its name."
    )]
    pub(super) async fn preview_catalog(
        &self,
        Parameters(ask): Parameters<PreviewCatalog>,
    ) -> Result<CallToolResult, ToolFailure> {
        let count = ask.ids.len();
        if !(1..=MAX_PREVIEW).contains(&count) {
            let message = format!("invalid ids: expected 1..={MAX_PREVIEW} ids, got {count}");
            return Err(ToolFailure::new(message));
        }
        let pictures = ask.ids.iter().map(|id| picture(&self.ports, id));
        let pictures = pictures.collect::<Result<Vec<_>, _>>()?;
        let items: Vec<ContactItem<'_>> = pictures
            .iter()
            .map(|(label, png)| ContactItem { label, png })
            .collect();
        let sheet =
            render_contact_sheet(&items).map_err(|error| ToolFailure::new(error.to_string()))?;
        let labels: Vec<&str> = items.iter().map(|item| item.label).collect();
        Ok(CallToolResult::success(vec![
            ContentBlock::image(STANDARD.encode(sheet), "image/png"),
            ContentBlock::text(labels.join(", ")),
        ]))
    }
}

#[cfg(test)]
mod tests;
