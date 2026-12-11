//! Para onde a biblioteca anda: os lugares, o caminho da barra, os destinos do
//! "Mover para…" e a regra do arrastar, tudo derivado da vista e da árvore de
//! pastas do core.

use std::collections::HashMap;

use daidalos_api::folders::FolderSummary;
use daidalos_api::library::{FolderId, MapId, TagId};
use daidalos_api::maps::{MapListQuery, MapScope, MapSort, SearchText};
use daidalos_core::library::{FolderName, FolderTree, TagName};

use super::LibraryView;

/// Onde a biblioteca está aberta.
///
/// # Examples
///
/// ```
/// use daidalos_app::state::LibraryPlace;
///
/// assert_eq!(LibraryPlace::default(), LibraryPlace::Folder(None));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LibraryPlace {
    /// Uma pasta; `None` é a raiz "Biblioteca".
    Folder(Option<FolderId>),
    /// Os mapas de uma tag, na biblioteca toda.
    Tag(TagId),
    /// A busca na biblioteca toda.
    Search(SearchText),
    /// A lixeira.
    Trash,
}

impl Default for LibraryPlace {
    fn default() -> Self {
        Self::Folder(None)
    }
}

impl LibraryPlace {
    /// A consulta de mapas deste lugar; a lixeira não tem (lê `GET /trash`).
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_api::maps::MapSort;
    /// use daidalos_app::state::LibraryPlace;
    ///
    /// assert!(LibraryPlace::Trash.map_query(MapSort::Edited).is_none());
    /// assert!(LibraryPlace::Folder(None).map_query(MapSort::Name).is_some());
    /// ```
    #[must_use]
    pub fn map_query(&self, sort: MapSort) -> Option<MapListQuery> {
        let scope = match self {
            Self::Folder(folder) => MapScope::Folder(folder.clone()),
            Self::Tag(tag) => MapScope::Tag(tag.clone()),
            Self::Search(text) => MapScope::Search(text.clone()),
            Self::Trash => return None,
        };
        Some(MapListQuery { scope, sort })
    }
}

/// O que o rótulo de um nível do caminho mostra; o texto fixo vem do Fluent.
///
/// # Examples
///
/// ```
/// use daidalos_app::state::CrumbLabel;
///
/// assert_ne!(CrumbLabel::Library, CrumbLabel::Trash);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CrumbLabel {
    /// A raiz, "Biblioteca".
    Library,
    /// Uma pasta.
    Folder(FolderName),
    /// Uma tag.
    Tag(TagName),
    /// A busca, com o texto buscado.
    Search(SearchText),
    /// A lixeira.
    Trash,
}

/// Um nível do caminho: o rótulo e o lugar que o clique abre.
///
/// # Examples
///
/// ```
/// use daidalos_app::state::{CrumbLabel, LibraryView, breadcrumb};
///
/// assert_eq!(breadcrumb(&LibraryView::default())[0].label, CrumbLabel::Library);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Crumb {
    /// O que o nível mostra.
    pub label: CrumbLabel,
    /// O lugar que ele abre.
    pub place: LibraryPlace,
}

/// O caminho do lugar aberto, da "Biblioteca" até ele, para a barra.
///
/// # Examples
///
/// ```
/// use daidalos_app::state::{LibraryPlace, LibraryView, breadcrumb};
///
/// let (view, _) = LibraryView::default().go_to(LibraryPlace::Trash);
/// assert_eq!(breadcrumb(&view).len(), 2);
/// ```
#[must_use]
pub fn breadcrumb(view: &LibraryView) -> Vec<Crumb> {
    let last = match &view.place {
        LibraryPlace::Folder(folder) => return folder_path(view, folder.as_ref()),
        LibraryPlace::Tag(tag) => tag_crumb(view, tag),
        LibraryPlace::Search(text) => Some(Crumb {
            label: CrumbLabel::Search(text.clone()),
            place: view.place.clone(),
        }),
        LibraryPlace::Trash => Some(Crumb {
            label: CrumbLabel::Trash,
            place: LibraryPlace::Trash,
        }),
    };
    std::iter::once(library_crumb()).chain(last).collect()
}

/// O caminho de uma pasta, da "Biblioteca" até ela; também o "em <pasta>"
/// dos resultados de busca e de tag. Pasta desconhecida → só a raiz.
///
/// # Examples
///
/// ```
/// use daidalos_app::state::{LibraryView, folder_path};
///
/// assert_eq!(folder_path(&LibraryView::default(), None).len(), 1);
/// ```
#[must_use]
pub fn folder_path(view: &LibraryView, folder: Option<&FolderId>) -> Vec<Crumb> {
    let by_id: HashMap<&FolderId, &FolderSummary> = view
        .folders
        .folders
        .iter()
        .map(|summary| (&summary.id, summary))
        .collect();
    let mut path = Vec::new();
    let mut current = folder;
    // O limite segura um ciclo vindo de dado inconsistente.
    for _ in 0..by_id.len() {
        let Some(summary) = current.and_then(|id| by_id.get(id)) else {
            break;
        };
        path.push(folder_crumb(summary));
        current = summary.parent_id.as_ref();
    }
    path.push(library_crumb());
    path.reverse();
    path
}

/// As pastas filhas da pasta aberta, na ordem da biblioteca; fora de uma pasta, nenhuma.
///
/// # Examples
///
/// ```
/// use daidalos_app::state::{LibraryView, subfolders};
///
/// assert!(subfolders(&LibraryView::default()).is_empty());
/// ```
#[must_use]
pub fn subfolders(view: &LibraryView) -> Vec<&FolderSummary> {
    let LibraryPlace::Folder(open) = &view.place else {
        return Vec::new();
    };
    let folders = view.folders.folders.iter();
    folders
        .filter(|summary| summary.parent_id == *open)
        .collect()
}

fn library_crumb() -> Crumb {
    Crumb {
        label: CrumbLabel::Library,
        place: LibraryPlace::Folder(None),
    }
}

fn folder_crumb(summary: &FolderSummary) -> Crumb {
    Crumb {
        label: CrumbLabel::Folder(summary.name.clone()),
        place: LibraryPlace::Folder(Some(summary.id.clone())),
    }
}

fn tag_crumb(view: &LibraryView, tag: &TagId) -> Option<Crumb> {
    let summary = view.tags.iter().find(|summary| summary.id == *tag)?;
    Some(Crumb {
        label: CrumbLabel::Tag(summary.name.clone()),
        place: LibraryPlace::Tag(tag.clone()),
    })
}

/// Um mapa ou uma pasta da grade, para mover, arrastar ou mandar à lixeira.
///
/// # Examples
///
/// ```
/// use daidalos_api::library::MapId;
/// use daidalos_app::state::LibraryItem;
///
/// assert_eq!(LibraryItem::Map(MapId::new("m1")), LibraryItem::Map(MapId::new("m1")));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LibraryItem {
    /// Um mapa.
    Map(MapId),
    /// Uma pasta (com o que tem dentro).
    Folder(FolderId),
}

/// Um destino do "Mover para…", na ordem da árvore.
///
/// # Examples
///
/// ```
/// use daidalos_app::state::MoveTarget;
///
/// let root = MoveTarget { folder: None, name: None, depth: 0, enabled: true };
/// assert!(root.enabled);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveTarget {
    /// A pasta de destino; `None` é a raiz.
    pub folder: Option<FolderId>,
    /// O nome dela; `None` na raiz ("Biblioteca", pelo Fluent).
    pub name: Option<FolderName>,
    /// O nível na árvore: a raiz é 0.
    pub depth: u8,
    /// Falso para onde o item já está e para o que a biblioteca recusaria.
    pub enabled: bool,
}

/// Os destinos do "Mover para…": a raiz e toda pasta, desabilitando onde o item
/// já está e o que a biblioteca recusaria (a pasta dentro dela mesma, fundo demais).
/// Item que a vista não conhece → nenhum destino.
///
/// # Examples
///
/// ```
/// use daidalos_api::library::MapId;
/// use daidalos_app::state::{LibraryItem, LibraryView, move_targets};
///
/// let item = LibraryItem::Map(MapId::new("fora da vista"));
/// assert!(move_targets(&LibraryView::default(), &item).is_empty());
/// ```
#[must_use]
pub fn move_targets(view: &LibraryView, item: &LibraryItem) -> Vec<MoveTarget> {
    let Some(index) = FolderIndex::of(&view.folders.folders) else {
        return Vec::new();
    };
    let Some(located) = index.locate(view, item) else {
        return Vec::new();
    };
    let root = MoveTarget {
        folder: None,
        name: None,
        depth: 0,
        enabled: index.accepts(located, None),
    };
    let mut targets = vec![root];
    index.push_subtree(None, located, &mut targets);
    targets
}

/// Se soltar o item arrastado sobre `target` (`None` é a raiz) é um mover
/// válido: a mesma regra do [`move_targets`].
///
/// # Examples
///
/// ```
/// use daidalos_api::library::FolderId;
/// use daidalos_app::state::{LibraryItem, LibraryView, can_drop};
///
/// let item = LibraryItem::Folder(FolderId::new("f1"));
/// assert!(!can_drop(&LibraryView::default(), &item, None));
/// ```
#[must_use]
pub fn can_drop(view: &LibraryView, dragged: &LibraryItem, target: Option<&FolderId>) -> bool {
    let accepted = || -> Option<bool> {
        let index = FolderIndex::of(&view.folders.folders)?;
        let located = index.locate(view, dragged)?;
        let target = match target {
            Some(id) => Some(index.position(Some(id))?),
            None => None,
        };
        Some(index.accepts(located, target))
    };
    accepted().unwrap_or(false)
}

/// Onde o item está e, se for pasta, qual é (posições na lista de pastas).
#[derive(Debug, Clone, Copy)]
struct Located {
    folder: Option<usize>,
    current: Option<usize>,
}

/// As pastas da vista com um id `Copy` (a posição), como o `FolderTree` pede.
struct FolderIndex<'a> {
    folders: &'a [FolderSummary],
    positions: HashMap<&'a FolderId, usize>,
    parents: Vec<Option<usize>>,
    tree: FolderTree<usize>,
}

impl<'a> FolderIndex<'a> {
    fn of(folders: &'a [FolderSummary]) -> Option<Self> {
        let positions: HashMap<&FolderId, usize> = folders
            .iter()
            .enumerate()
            .map(|(at, summary)| (&summary.id, at))
            .collect();
        let parent_of = |summary: &FolderSummary| {
            let parent = summary.parent_id.as_ref()?;
            positions.get(parent).copied()
        };
        let parents: Vec<Option<usize>> = folders.iter().map(parent_of).collect();
        let tree = FolderTree::new(parents.iter().copied().enumerate()).ok()?;
        Some(Self {
            folders,
            positions,
            parents,
            tree,
        })
    }

    fn position(&self, id: Option<&FolderId>) -> Option<usize> {
        self.positions.get(id?).copied()
    }

    fn locate(&self, view: &LibraryView, item: &LibraryItem) -> Option<Located> {
        match item {
            LibraryItem::Map(id) => {
                let map = view.maps.iter().find(|map| map.id == *id)?;
                let current = self.position(map.folder_id.as_ref());
                Some(Located {
                    folder: None,
                    current,
                })
            }
            LibraryItem::Folder(id) => {
                let at = self.position(Some(id))?;
                let current = self.parents.get(at).copied().flatten();
                Some(Located {
                    folder: Some(at),
                    current,
                })
            }
        }
    }

    fn accepts(&self, item: Located, target: Option<usize>) -> bool {
        if target == item.current {
            return false;
        }
        item.folder
            .is_none_or(|folder| self.tree.check_move(folder, target).is_ok())
    }

    fn push_subtree(&self, parent: Option<usize>, item: Located, targets: &mut Vec<MoveTarget>) {
        let children = self.parents.iter().enumerate();
        for (at, _) in children.filter(|(_, of)| **of == parent) {
            targets.push(self.target(at, item));
            self.push_subtree(Some(at), item, targets);
        }
    }

    fn target(&self, at: usize, item: Located) -> MoveTarget {
        let summary = self.folders.get(at);
        MoveTarget {
            folder: summary.map(|summary| summary.id.clone()),
            name: summary.map(|summary| summary.name.clone()),
            depth: self.tree.depth(at),
            enabled: self.accepts(item, Some(at)),
        }
    }
}
