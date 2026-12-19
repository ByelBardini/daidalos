//! "Tags…" de um mapa: leva as tags da biblioteca ao [`TagsDialog`]
//! compartilhado.

use daidalos_api::library::MapId;
use daidalos_api::maps::TagRef;
use daidalos_api::tags::TagSummary;
use daidalos_core::library::TagName;
use dioxus::prelude::*;

use crate::components::{TagChoice, TagsDialog};
use crate::i18n::{MessageArg, use_translator};

/// As tags que o mapa passa a ter (as novas são criadas pelo nome).
///
/// # Examples
///
/// ```
/// use daidalos_api::library::MapId;
/// use daidalos_app::routes::library::SetTagsRequest;
/// use daidalos_core::library::TagName;
///
/// let request = SetTagsRequest { map: MapId::new("cripta"), names: vec![TagName::new("ses")?] };
/// assert_eq!(request.names.len(), 1);
/// # Ok::<(), daidalos_core::library::TagNameError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetTagsRequest {
    /// O mapa marcado.
    pub map: MapId,
    /// Os nomes marcados, na ordem da lista.
    pub names: Vec<TagName>,
}

/// O diálogo das tags de `map_name`: `on_save` recebe os nomes marcados.
#[component]
pub(super) fn MapTagsDialog(
    map_name: String,
    tags: Vec<TagSummary>,
    marked: Vec<TagRef>,
    on_save: EventHandler<Vec<TagName>>,
    on_close: EventHandler<()>,
) -> Element {
    let translator = use_translator();
    let title = translator.tr_with(
        "library-tags-title",
        &[("name", MessageArg::from(map_name.as_str()))],
    );
    let choices: Vec<TagChoice> = tags.into_iter().map(map_tag_choice).collect();
    let marked: Vec<TagName> = marked.into_iter().map(|tag| tag.name).collect();
    rsx! {
        TagsDialog { title, tags: choices, marked, on_save, on_close }
    }
}

fn map_tag_choice(tag: TagSummary) -> TagChoice {
    TagChoice {
        name: tag.name,
        count: tag.map_count,
    }
}

#[cfg(test)]
mod tests;
