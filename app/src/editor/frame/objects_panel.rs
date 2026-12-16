//! Painel Objetos (telas `#objetos-*`): busca, tema, a grade do set, os
//! importados com o botão de importar, os kits e o aviso dos que faltam. O painel só
//! mostra e avisa: quem usa a ferramenta decide o que fica marcado.

mod catalog;
mod choice;
mod import;
mod kits;

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::Arc;

use daidalos_core::document::{ContentHash, ObjectRef};
use dioxus::prelude::*;

use self::catalog::{
    Shelf, UploadTile, matches_search, missing_count, pack_of, pack_thumbnail, upload_tiles,
};
pub use self::choice::ObjectChoice;
use self::import::ImportSection;
use crate::components::{FormMessage, FormMessageTone, KitJob, SearchField};
use crate::editor::ObjectImports;
use crate::i18n::{MessageArg, use_translator};
use crate::services::{ObjectPack, ObjectStore, ObjectTheme, PackObject};

/// O que o usuário fez no painel.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::ObjectsPanelEvent;
///
/// assert_eq!(ObjectsPanelEvent::Imported, ObjectsPanelEvent::Imported);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub enum ObjectsPanelEvent {
    /// Clicou num objeto (do set ou importado).
    Pick(ObjectChoice),
    /// Um arquivo novo entrou no cache.
    Imported,
}

/// O que o painel recebe de quem o mostra.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::ObjectsPanelState;
///
/// assert!(ObjectsPanelState::default().chosen.is_empty());
/// ```
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ObjectsPanelState {
    /// Os marcados na grade (um na ferramenta Objeto, vários na Dispersão).
    pub chosen: Vec<ObjectRef>,
    /// A referência de cada objeto colocado no mapa, para avisar os ausentes.
    pub placed: Vec<ObjectRef>,
}

/// O painel Objetos. Lê do contexto o `Arc<dyn ObjectStore>`, o
/// `Arc<dyn TextureFilePicker>` e, se há, os estados do `KitHost`; sem ele o
/// painel não mostra kits.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::{ObjectsPanel, ObjectsPanelState};
/// use daidalos_app::i18n::Translator;
/// use dioxus::prelude::*;
///
/// fn objects() -> Element {
///     rsx! { ObjectsPanel { state: ObjectsPanelState::default(), on_event: |_| {} } }
/// }
/// # let mut dom = VirtualDom::new(objects);
/// # dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("Barril"));
/// ```
#[component]
pub fn ObjectsPanel(
    state: ObjectsPanelState,
    on_event: EventHandler<ObjectsPanelEvent>,
) -> Element {
    let translator = use_translator();
    let store = use_hook(try_consume_context::<Arc<dyn ObjectStore>>);
    let query = use_signal(String::new);
    let shelf = use_signal(|| Shelf::Theme(ObjectTheme::Dungeon));
    let reader = store.clone();
    let mut uploads = use_signal(move || upload_tiles(reader.as_deref()));
    let kits = kits::use_kit_shelves(store.clone(), on_event);
    let thumbnails = kits.thumbnails.clone();
    let imported = move |()| {
        uploads.set(upload_tiles(store.as_deref()));
        thumbnails.forget();
        on_event.call(ObjectsPanelEvent::Imported);
    };
    let open = kits.open(shelf());
    let searching = !query.read().trim().is_empty();
    rsx! {
        div { class: "objects-panel",
            p { class: "objects-title", {translator.tr("object-panel-title")} }
            Filters { query, shelf, open: open.clone(), kits: kits.names() }
            if let Some(kit) = kits.opened(&open).filter(|_| !searching) {
                kits::KitShelf {
                    tiles: kits.tiles_of(kit),
                    name: kit.name.clone(),
                    textures: kit.textures.len(),
                    chosen: state.chosen,
                    shelf,
                    on_event,
                }
            } else {
                Shelves {
                    query: query(),
                    shelf: open,
                    uploads: uploads(),
                    found: kits.found(&query.read()),
                    chosen: state.chosen,
                    on_event,
                }
            }
            MissingNotice { placed: state.placed }
            if kits.hosted {
                KitJob {}
                div { class: "kit-actions",
                    ImportSection { on_imported: imported }
                    kits::ImportKitButton {}
                }
            } else {
                ImportSection { on_imported: imported }
            }
        }
    }
}

#[component]
fn Filters(query: Signal<String>, shelf: Signal<Shelf>, open: Shelf, kits: Vec<String>) -> Element {
    let translator = use_translator();
    let mut query = query;
    let mut shelf = shelf;
    let shelves = ObjectTheme::ALL.map(Shelf::Theme);
    rsx! {
        // As teclas digitadas na busca não são atalhos do editor.
        div { onkeydown: |event| event.stop_propagation(),
            SearchField {
                value: query(),
                placeholder: translator.tr("object-search-placeholder"),
                aria_label: translator.tr("object-search"),
                clear_label: translator.tr("object-search-clear"),
                oninput: move |text| query.set(text),
                on_clear: move |()| query.set(String::new()),
            }
        }
        select {
            class: "objects-theme",
            aria_label: translator.tr("object-theme"),
            onchange: move |event: FormEvent| shelf.set(Shelf::from_value(&event.value())),
            for option in shelves {
                ShelfOption { key: "{option.value()}", option, open: open.clone() }
            }
            if !kits.is_empty() {
                optgroup { label: translator.tr("kits-theme-group"),
                    for option in kits.into_iter().map(Shelf::Kit) {
                        ShelfOption { key: "{option.value()}", option, open: open.clone() }
                    }
                }
            }
            ShelfOption { option: Shelf::Uploads, open }
        }
    }
}

#[component]
fn ShelfOption(option: Shelf, open: Shelf) -> Element {
    let translator = use_translator();
    rsx! {
        option {
            value: option.value(),
            selected: option == open,
            {option.label(&translator)}
        }
    }
}

/// A grade do set e a dos importados, já filtradas pela busca, com os achados
/// nos kits entre as duas.
#[component]
fn Shelves(
    query: String,
    shelf: Shelf,
    uploads: Vec<UploadTile>,
    found: Vec<kits::FoundInKit>,
    chosen: Vec<ObjectRef>,
    on_event: EventHandler<ObjectsPanelEvent>,
) -> Element {
    let translator = use_translator();
    let searching = !query.trim().is_empty();
    let mut pack = pack_of(&shelf, searching);
    pack.retain(|object| matches_search(&translator.tr(object.name_key), &query));
    let pack: Vec<&'static str> = pack.iter().map(|object| object.id).collect();
    let mut mine = uploads;
    mine.retain(|tile| matches_search(&tile.object.name, &query));
    let nothing = searching && pack.is_empty() && found.is_empty() && mine.is_empty();
    rsx! {
        if nothing {
            p { class: "objects-note", role: "status", {translator.tr("object-search-empty")} }
        } else {
            if !pack.is_empty() {
                PackGrid { pack, chosen: chosen.clone(), on_event }
            }
            kits::FoundKits { found, chosen: chosen.clone(), on_event }
            p { class: "objects-title", {translator.tr("object-uploads-title")} }
            if mine.is_empty() && !searching {
                p { class: "objects-note", {translator.tr("object-uploads-empty")} }
            }
            UploadsGrid { uploads: mine, chosen, on_event }
        }
    }
}

#[component]
fn PackGrid(
    pack: Vec<&'static str>,
    chosen: Vec<ObjectRef>,
    on_event: EventHandler<ObjectsPanelEvent>,
) -> Element {
    let translator = use_translator();
    let tile = |object: &'static PackObject| {
        let choice = ObjectChoice::of_pack(object)?;
        let name = translator.tr(object.name_key);
        Some((object.id, name, pack_thumbnail(object).to_owned(), choice))
    };
    let tiles = pack.into_iter().filter_map(ObjectPack::find);
    rsx! {
        div { class: "objects-grid",
            for (id, name, uri, choice) in tiles.filter_map(tile) {
                Tile { key: "{id}", name, uri, pressed: chosen.contains(&choice.asset), choice, on_event }
            }
        }
    }
}

#[component]
fn UploadsGrid(
    uploads: Vec<UploadTile>,
    chosen: Vec<ObjectRef>,
    on_event: EventHandler<ObjectsPanelEvent>,
) -> Element {
    if uploads.is_empty() {
        return rsx! {};
    }
    let tile = |upload: UploadTile| {
        let hash = upload.object.hash;
        let choice = ObjectChoice::upload(hash.clone(), upload.object.size);
        (hash, upload.object.name, upload.uri, choice)
    };
    rsx! {
        div { class: "objects-grid",
            for (hash, name, uri, choice) in uploads.into_iter().map(tile) {
                Tile { key: "{hash.as_str()}", name, uri, pressed: chosen.contains(&choice.asset), choice, on_event }
            }
        }
    }
}

#[component]
fn Tile(
    name: String,
    uri: Option<String>,
    pressed: bool,
    choice: ObjectChoice,
    on_event: EventHandler<ObjectsPanelEvent>,
) -> Element {
    rsx! {
        button {
            class: "object-tile",
            r#type: "button",
            title: "{name}",
            aria_label: "{name}",
            aria_pressed: pressed.to_string(),
            onclick: move |_| on_event.call(ObjectsPanelEvent::Pick(choice.clone())),
            img { class: "object-tile__image", src: uri, alt: "" }
            span { class: "object-tile__name", "{name}" }
        }
    }
}

#[component]
fn MissingNotice(placed: Vec<ObjectRef>) -> Element {
    let translator = use_translator();
    let store = use_hook(try_consume_context::<Arc<dyn ObjectStore>>);
    let present = use_hook(|| Rc::new(RefCell::new(HashSet::<ContentHash>::new())));
    if let Some(ObjectImports(imports)) = try_consume_context() {
        imports.read();
    }
    let count = missing_count(&placed, store.as_deref(), &mut present.borrow_mut());
    if count == 0 {
        return rsx! {};
    }
    let text = translator.tr_with("object-missing", &[("count", MessageArg::from(count))]);
    rsx! { FormMessage { tone: FormMessageTone::Neutral, text } }
}

#[cfg(test)]
mod tests;
