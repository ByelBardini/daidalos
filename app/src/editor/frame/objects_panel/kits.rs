//! Os kits no painel Objetos (telas `#kits-painel*`): o kit aberto em grupos por
//! subpasta, os achados pela busca, "Importar kit…" e "Remover kit".

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use daidalos_core::document::{ContentHash, ObjectRef};
use dioxus::prelude::*;

use super::catalog::{Shelf, data_uri};
use super::{ObjectChoice, ObjectsPanelEvent, TagSearch, Tile};
use crate::components::{KitRemoveDialog, kit_counts};
use crate::i18n::use_translator;
use crate::services::{Kit, KitObject, ObjectStore, ObjectTheme};
use crate::state::{KitCatalog, KitDriver, KitImportStatus, KitRevision};

/// Um objeto de kit com a miniatura já lida do cache.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct KitTile {
    object: KitObject,
    uri: Option<String>,
}

/// O que a busca achou num kit.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct FoundInKit {
    name: String,
    tiles: Vec<KitTile>,
}

/// As miniaturas já lidas, por hash. Só o que é desenhado chega a ser lido: o
/// kit aberto ou os achados pela busca.
#[derive(Clone)]
pub(super) struct KitThumbnails {
    store: Option<Arc<dyn ObjectStore>>,
    read: Rc<RefCell<HashMap<ContentHash, Option<String>>>>,
}

impl KitThumbnails {
    fn new(store: Option<Arc<dyn ObjectStore>>) -> Self {
        Self {
            store,
            read: Rc::default(),
        }
    }

    /// Uma imagem ausente pode ter chegado ao disco: tudo é lido de novo.
    pub(super) fn forget(&self) {
        self.read.borrow_mut().clear();
    }

    fn tile(&self, object: &KitObject) -> KitTile {
        let mut read = self.read.borrow_mut();
        let uri = read
            .entry(object.hash.clone())
            .or_insert_with(|| self.load(&object.hash));
        KitTile {
            object: object.clone(),
            uri: uri.clone(),
        }
    }

    fn load(&self, hash: &ContentHash) -> Option<String> {
        let bytes = self.store.as_deref()?.load(hash).ok().flatten()?;
        Some(data_uri(&bytes))
    }
}

/// Os kits como o painel os vê neste desenho.
pub(super) struct KitShelves {
    /// Se há o `KitHost` no contexto.
    pub(super) hosted: bool,
    kits: Vec<Kit>,
    pub(super) thumbnails: KitThumbnails,
}

impl KitShelves {
    pub(super) fn list(&self) -> &[Kit] {
        &self.kits
    }

    pub(super) fn names(&self) -> Vec<String> {
        self.kits.iter().map(|kit| kit.name.clone()).collect()
    }

    /// A prateleira que vale: a de um kit que saiu da lista volta à Masmorra.
    pub(super) fn open(&self, picked: Shelf) -> Shelf {
        let Shelf::Kit(name) = &picked else {
            return picked;
        };
        if self.kits.iter().any(|kit| kit.name == *name) {
            return picked;
        }
        Shelf::Theme(ObjectTheme::Dungeon)
    }

    pub(super) fn opened(&self, open: &Shelf) -> Option<&Kit> {
        let Shelf::Kit(name) = open else {
            return None;
        };
        self.kits.iter().find(|kit| kit.name == *name)
    }

    pub(super) fn tiles_of(&self, kit: &Kit) -> Vec<KitTile> {
        let objects = kit.objects.iter();
        objects.map(|object| self.thumbnails.tile(object)).collect()
    }

    /// Os objetos de cada kit cujo nome ou tag casa com a busca; sem busca, nenhum.
    pub(super) fn found(&self, query: &str, search: &TagSearch) -> Vec<FoundInKit> {
        if query.trim().is_empty() {
            return Vec::new();
        }
        let in_kit = |kit: &Kit| {
            let objects = kit.objects.iter();
            let matching = objects.filter(|object| {
                let hash = object.hash.clone();
                search.matches(Some(&ObjectRef::Upload { hash }), &object.name, query)
            });
            let tiles: Vec<KitTile> = matching
                .map(|object| self.thumbnails.tile(object))
                .collect();
            (!tiles.is_empty()).then(|| FoundInKit {
                name: kit.name.clone(),
                tiles,
            })
        };
        self.kits.iter().filter_map(in_kit).collect()
    }
}

/// Lê os kits do contexto e avisa `Imported` quando o catálogo muda: uma imagem
/// que faltava no mapa pode ter chegado.
pub(super) fn use_kit_shelves(
    store: Option<Arc<dyn ObjectStore>>,
    on_event: EventHandler<ObjectsPanelEvent>,
) -> KitShelves {
    let catalog = try_use_context::<Signal<KitCatalog>>();
    let revision = try_use_context::<Signal<KitRevision>>();
    let thumbnails = use_hook(|| KitThumbnails::new(store));
    let cache = thumbnails.clone();
    // Começa na revisão inicial, não na atual: uma importação que terminou com
    // o painel desmontado ainda é avisada quando ele volta.
    let seen = use_hook(|| Rc::new(Cell::new(KitRevision::default())));
    use_effect(move || {
        let Some(revision) = revision else {
            return;
        };
        let now = revision();
        if seen.replace(now) == now {
            return;
        }
        cache.forget();
        on_event.call(ObjectsPanelEvent::Imported);
    });
    let kits = catalog.map(|catalog| catalog.read().kits().to_vec());
    KitShelves {
        hosted: kits.is_some(),
        kits: kits.unwrap_or_default(),
        thumbnails,
    }
}

/// Os objetos por subpasta, na ordem em que os grupos aparecem; a raiz primeiro.
fn grouped(tiles: Vec<KitTile>) -> Vec<(Option<String>, Vec<KitTile>)> {
    let mut groups: Vec<(Option<String>, Vec<KitTile>)> = Vec::new();
    for tile in tiles {
        let group = tile.object.group.clone();
        match groups.iter_mut().find(|(name, _)| *name == group) {
            Some((_, members)) => members.push(tile),
            None => groups.push((group, vec![tile])),
        }
    }
    groups.sort_by_key(|(name, _)| name.is_some());
    groups
}

/// O kit aberto: contagem, "Remover kit" e os objetos em grupos.
#[component]
pub(super) fn KitShelf(
    tiles: Vec<KitTile>,
    name: String,
    textures: usize,
    chosen: Vec<ObjectRef>,
    shelf: Signal<Shelf>,
    on_event: EventHandler<ObjectsPanelEvent>,
) -> Element {
    let translator = use_translator();
    let counts = kit_counts(&translator, tiles.len(), textures);
    rsx! {
        KitHead { name, counts, shelf }
        if tiles.is_empty() {
            p { class: "objects-note", {translator.tr("kits-no-objects")} }
        }
        for (group, members) in grouped(tiles) {
            if let Some(title) = group {
                p { class: "kit-group", "{title}" }
            }
            KitGrid { tiles: members, chosen: chosen.clone(), on_event }
        }
    }
}

#[component]
fn KitHead(name: String, counts: String, shelf: Signal<Shelf>) -> Element {
    let translator = use_translator();
    let mut confirming = use_signal(|| None::<String>);
    let mut shelf = shelf;
    let label = translator.tr("kits-remove-kit");
    rsx! {
        div { class: "kit-head",
            span { class: "kit-head__count", "{counts}" }
            button {
                class: "text-button text-button--destructive",
                r#type: "button",
                aria_label: "{label}",
                onclick: move |_| confirming.set(Some(name.clone())),
                "{label}"
            }
        }
        if let Some(asked) = confirming() {
            // As teclas apertadas no diálogo não são atalhos do editor.
            div { onkeydown: |event| event.stop_propagation(),
                KitRemoveDialog {
                    name: asked,
                    on_cancel: move |()| confirming.set(None),
                    on_removed: move |()| {
                        confirming.set(None);
                        shelf.set(Shelf::Theme(ObjectTheme::Dungeon));
                    },
                }
            }
        }
    }
}

/// Os achados pela busca, um bloco por kit com o nome dele.
#[component]
pub(super) fn FoundKits(
    found: Vec<FoundInKit>,
    chosen: Vec<ObjectRef>,
    on_event: EventHandler<ObjectsPanelEvent>,
) -> Element {
    rsx! {
        for kit in found {
            FoundKit { key: "{kit.name}", kit, chosen: chosen.clone(), on_event }
        }
    }
}

#[component]
fn FoundKit(
    kit: FoundInKit,
    chosen: Vec<ObjectRef>,
    on_event: EventHandler<ObjectsPanelEvent>,
) -> Element {
    rsx! {
        p { class: "kit-group", "{kit.name}" }
        KitGrid { tiles: kit.tiles, chosen, on_event }
    }
}

#[component]
fn KitGrid(
    tiles: Vec<KitTile>,
    chosen: Vec<ObjectRef>,
    on_event: EventHandler<ObjectsPanelEvent>,
) -> Element {
    let tile = |(index, tile): (usize, KitTile)| {
        let choice = ObjectChoice::of_kit(&tile.object);
        // Dois arquivos idênticos têm o mesmo hash: o índice separa as chaves.
        let key = format!("{index}-{}", tile.object.hash.as_str());
        (key, tile.object.name, tile.uri, choice)
    };
    rsx! {
        div { class: "objects-grid",
            for (key, name, uri, choice) in tiles.into_iter().enumerate().map(tile) {
                Tile { key: "{key}", name, uri, pressed: chosen.contains(&choice.asset), choice, on_event }
            }
        }
    }
}

#[component]
pub(super) fn ImportKitButton() -> Element {
    let translator = use_translator();
    let driver = try_use_context::<KitDriver>();
    let status = try_use_context::<Signal<KitImportStatus>>();
    let (Some(driver), Some(status)) = (driver, status) else {
        return rsx! {};
    };
    let label = translator.tr("kits-import");
    rsx! {
        button {
            class: "secondary-button secondary-button--small",
            r#type: "button",
            disabled: status.read().is_running(),
            aria_label: "{label}",
            onclick: move |_| driver.start(),
            "{label}"
        }
    }
}

#[cfg(test)]
mod tests;
