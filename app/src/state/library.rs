//! A biblioteca como máquina pura: o lugar aberto, o que a tela mostra e o que
//! o driver precisa buscar. Sem async, I/O nem relógio; o texto de cada aviso
//! fica no Fluent da tela.

mod navigation;

use daidalos_api::folders::FolderListResponse;
use daidalos_api::library::FolderId;
use daidalos_api::maps::{MapSort, MapSummary, SearchText};
use daidalos_api::tags::TagSummary;
use daidalos_api::trash::TrashItem;

pub use self::navigation::{
    Crumb, CrumbLabel, LibraryItem, LibraryPlace, MoveTarget, breadcrumb, can_drop, folder_path,
    move_targets, subfolders,
};
use crate::services::LibraryFailure;

/// Se a área já tem o que mostrar.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::LibraryFailure;
/// use daidalos_app::state::LoadState;
///
/// assert_ne!(LoadState::Ready, LoadState::Failed(LibraryFailure::Storage));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadState {
    /// Esperando a primeira leitura do lugar.
    Loading,
    /// A leitura chegou.
    Ready,
    /// A leitura falhou: a área mostra o erro e "Tentar de novo".
    Failed(LibraryFailure),
}

/// Qual ação da tela terminou, para o aviso dizer o que falhou.
///
/// # Examples
///
/// ```
/// use daidalos_app::state::LibraryAction;
///
/// assert_ne!(LibraryAction::RenameMap, LibraryAction::RenameFolder);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryAction {
    /// Criar mapa.
    CreateMap,
    /// Renomear mapa.
    RenameMap,
    /// Mover mapa ou pasta.
    MoveItem,
    /// Duplicar mapa como modelo.
    DuplicateMap,
    /// Mandar mapa ou pasta para a lixeira.
    TrashItem,
    /// Criar pasta.
    CreateFolder,
    /// Renomear pasta.
    RenameFolder,
    /// Trocar as tags de um mapa.
    SetTags,
    /// Renomear tag.
    RenameTag,
    /// Apagar tag.
    DeleteTag,
    /// Restaurar da lixeira.
    Restore,
    /// Apagar de vez um item da lixeira.
    Purge,
    /// Esvaziar a lixeira.
    EmptyTrash,
}

/// O aviso no topo da área; o texto vem do Fluent da tela.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::LibraryFailure;
/// use daidalos_app::state::{LibraryAction, LibraryNotice};
///
/// let notice = LibraryNotice::ActionFailed {
///     action: LibraryAction::DuplicateMap,
///     failure: LibraryFailure::Storage,
/// };
/// assert_ne!(notice, LibraryNotice::VersionConflict);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LibraryNotice {
    /// A ação não deu certo e os dados não mudaram.
    ActionFailed {
        /// O que se tentou.
        action: LibraryAction,
        /// Por que falhou.
        failure: LibraryFailure,
    },
    /// O item restaurado voltou para a raiz: a pasta de origem está na lixeira.
    RestoredToRoot {
        /// Nome do item restaurado.
        name: String,
        /// Nome da pasta de onde ele saiu.
        origin: Option<String>,
    },
    /// O mapa mudou em outro computador; a biblioteca foi relida.
    VersionConflict,
}

/// Como terminou uma ação que deu certo.
///
/// # Examples
///
/// ```
/// use daidalos_app::state::ActionOutcome;
///
/// assert_ne!(ActionOutcome::Done, ActionOutcome::RestoredToRoot { name: "Ponte".into(), origin: None });
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActionOutcome {
    /// Feita, sem nada a avisar.
    Done,
    /// Restaurada, mas para a raiz (o órfão).
    RestoredToRoot {
        /// Nome do item restaurado.
        name: String,
        /// Nome da pasta de onde ele saiu.
        origin: Option<String>,
    },
}

/// O que ler para mostrar um lugar numa ordem.
///
/// # Examples
///
/// ```
/// use daidalos_api::maps::MapSort;
/// use daidalos_app::state::{FetchRequest, LibraryPlace};
///
/// let request = FetchRequest { place: LibraryPlace::Trash, sort: MapSort::Edited };
/// assert_eq!(request.place, LibraryPlace::Trash);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FetchRequest {
    /// O lugar.
    pub place: LibraryPlace,
    /// A ordem dos mapas.
    pub sort: MapSort,
}

/// A lista da área: mapas de um lugar ou itens da lixeira.
///
/// # Examples
///
/// ```
/// use daidalos_app::state::LibraryListing;
///
/// assert_ne!(LibraryListing::Maps(Vec::new()), LibraryListing::Trash(Vec::new()));
/// ```
#[derive(Debug, Clone, PartialEq)]
pub enum LibraryListing {
    /// Os mapas do lugar.
    Maps(Vec<MapSummary>),
    /// Os itens da lixeira.
    Trash(Vec<TrashItem>),
}

/// Uma leitura completa: o painel (pastas e tags) e a lista da área.
///
/// # Examples
///
/// ```
/// use daidalos_api::folders::FolderListResponse;
/// use daidalos_app::state::{LibraryContents, LibraryListing};
///
/// let contents = LibraryContents {
///     folders: FolderListResponse { folders: Vec::new(), root_map_count: 0 },
///     tags: Vec::new(),
///     listing: LibraryListing::Maps(Vec::new()),
/// };
/// assert!(contents.tags.is_empty());
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryContents {
    /// As pastas e a contagem da raiz.
    pub folders: FolderListResponse,
    /// As tags com a contagem.
    pub tags: Vec<TagSummary>,
    /// A lista da área.
    pub listing: LibraryListing,
}

/// O que o driver precisa fazer depois de uma transição.
///
/// # Examples
///
/// ```
/// use daidalos_app::state::{LibraryEffect, LibraryPlace, LibraryView};
///
/// let (_, effects) = LibraryView::default().go_to(LibraryPlace::Trash);
/// assert!(matches!(&effects[..], [LibraryEffect::Fetch(_)]));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LibraryEffect {
    /// Ler o painel e a lista do lugar.
    Fetch(FetchRequest),
}

/// A vista seguinte e o que o driver faz por ela.
pub type LibraryTransition = (LibraryView, Vec<LibraryEffect>);

/// Tudo o que a tela da biblioteca mostra.
///
/// # Examples
///
/// ```
/// use daidalos_app::state::{LibraryView, LoadState};
///
/// assert_eq!(LibraryView::default().load, LoadState::Loading);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryView {
    /// O lugar aberto.
    pub place: LibraryPlace,
    /// A ordem dos mapas (não persiste).
    pub sort: MapSort,
    /// Se a área já tem o que mostrar.
    pub load: LoadState,
    /// As pastas do painel e a contagem da raiz.
    pub folders: FolderListResponse,
    /// As tags do painel.
    pub tags: Vec<TagSummary>,
    /// Os mapas do lugar.
    pub maps: Vec<MapSummary>,
    /// Os itens da lixeira.
    pub trash: Vec<TrashItem>,
    /// O aviso da última ação.
    pub notice: Option<LibraryNotice>,
    /// O lugar de antes da busca, para a busca vazia voltar a ele.
    pub before_search: Option<LibraryPlace>,
}

impl Default for LibraryView {
    fn default() -> Self {
        Self {
            place: LibraryPlace::default(),
            sort: MapSort::default(),
            load: LoadState::Loading,
            folders: FolderListResponse {
                folders: Vec::new(),
                root_map_count: 0,
            },
            tags: Vec::new(),
            maps: Vec::new(),
            trash: Vec::new(),
            notice: None,
            before_search: None,
        }
    }
}

impl LibraryView {
    /// Abre um lugar: a área espera a leitura e o aviso some.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::state::{LibraryPlace, LibraryView, LoadState};
    ///
    /// let (view, effects) = LibraryView::default().go_to(LibraryPlace::Trash);
    /// assert_eq!((view.load, effects.len()), (LoadState::Loading, 1));
    /// ```
    #[must_use]
    pub fn go_to(&self, place: LibraryPlace) -> LibraryTransition {
        let before_search = match (&place, &self.place) {
            (LibraryPlace::Search(_), LibraryPlace::Search(_)) => self.before_search.clone(),
            (LibraryPlace::Search(_), current) => Some(current.clone()),
            _ => None,
        };
        let view = Self {
            place,
            load: LoadState::Loading,
            notice: None,
            before_search,
            ..self.clone()
        };
        view.with_fetch()
    }

    /// Troca a ordem e relê o lugar.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_api::maps::MapSort;
    /// use daidalos_app::state::LibraryView;
    ///
    /// let (view, _) = LibraryView::default().set_sort(MapSort::Name);
    /// assert_eq!(view.sort, MapSort::Name);
    /// ```
    #[must_use]
    pub fn set_sort(&self, sort: MapSort) -> LibraryTransition {
        let view = Self {
            sort,
            load: LoadState::Loading,
            notice: None,
            ..self.clone()
        };
        view.with_fetch()
    }

    /// Busca na biblioteca toda; texto em branco volta ao lugar de antes da
    /// busca, e texto longo demais não muda nada.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::state::{LibraryPlace, LibraryView};
    ///
    /// let (searching, _) = LibraryView::default().search("cripta");
    /// let (back, _) = searching.search("  ");
    /// assert_eq!(back.place, LibraryPlace::Folder(None));
    /// ```
    #[must_use]
    pub fn search(&self, text: &str) -> LibraryTransition {
        if let Ok(found) = SearchText::new(text) {
            return self.go_to(LibraryPlace::Search(found));
        }
        let searching = matches!(self.place, LibraryPlace::Search(_));
        if !searching || !text.trim().is_empty() {
            return (self.clone(), Vec::new());
        }
        self.go_to(self.before_search.clone().unwrap_or_default())
    }

    /// "Tentar de novo": relê o lugar aberto.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::state::LibraryView;
    ///
    /// assert_eq!(LibraryView::default().retry().1.len(), 1);
    /// ```
    #[must_use]
    pub fn retry(&self) -> LibraryTransition {
        self.go_to(self.place.clone())
    }

    /// A leitura chegou. Uma resposta de um lugar ou ordem que já não está
    /// aberto é ignorada (o mestre andou enquanto ela vinha).
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::services::LibraryFailure;
    /// use daidalos_app::state::{LibraryView, LoadState};
    ///
    /// let view = LibraryView::default();
    /// let (failed, _) = view.on_fetched(&view.fetch_request(), Err(LibraryFailure::Storage));
    /// assert_eq!(failed.load, LoadState::Failed(LibraryFailure::Storage));
    /// ```
    #[must_use]
    pub fn on_fetched(
        &self,
        request: &FetchRequest,
        result: Result<LibraryContents, LibraryFailure>,
    ) -> LibraryTransition {
        if *request != self.fetch_request() {
            return (self.clone(), Vec::new());
        }
        let view = match result {
            Ok(contents) => self.with_contents(contents),
            Err(failure) => Self {
                load: LoadState::Failed(failure),
                ..self.clone()
            },
        };
        (view, Vec::new())
    }

    /// Uma ação terminou: deu certo → relê; falhou → aviso, e a grade não
    /// muda; versão velha → aviso e relê (o nome certo aparece).
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::services::LibraryFailure;
    /// use daidalos_app::state::{LibraryAction, LibraryView};
    ///
    /// let failed = Err(LibraryFailure::Storage);
    /// let (view, effects) = LibraryView::default().on_action_done(LibraryAction::DuplicateMap, failed);
    /// assert!(view.notice.is_some() && effects.is_empty());
    /// ```
    #[must_use]
    pub fn on_action_done(
        &self,
        action: LibraryAction,
        result: Result<ActionOutcome, LibraryFailure>,
    ) -> LibraryTransition {
        let (notice, reload) = notice_after(action, result);
        let view = Self {
            notice,
            ..self.clone()
        };
        if !reload {
            return (view, Vec::new());
        }
        view.with_fetch()
    }

    /// O que ler para o lugar e a ordem abertos.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::state::{LibraryPlace, LibraryView};
    ///
    /// assert_eq!(LibraryView::default().fetch_request().place, LibraryPlace::Folder(None));
    /// ```
    #[must_use]
    pub fn fetch_request(&self) -> FetchRequest {
        FetchRequest {
            place: self.place.clone(),
            sort: self.sort,
        }
    }

    /// A pasta aberta, onde nascem o mapa e a pasta novos; fora de uma pasta, a raiz.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::state::{LibraryPlace, LibraryView};
    ///
    /// let (view, _) = LibraryView::default().go_to(LibraryPlace::Trash);
    /// assert_eq!(view.current_folder(), None);
    /// ```
    #[must_use]
    pub fn current_folder(&self) -> Option<FolderId> {
        match &self.place {
            LibraryPlace::Folder(folder) => folder.clone(),
            _ => None,
        }
    }

    fn with_fetch(self) -> LibraryTransition {
        let effects = vec![LibraryEffect::Fetch(self.fetch_request())];
        (self, effects)
    }

    fn with_contents(&self, contents: LibraryContents) -> Self {
        let mut view = Self {
            load: LoadState::Ready,
            folders: contents.folders,
            tags: contents.tags,
            ..self.clone()
        };
        match contents.listing {
            LibraryListing::Maps(maps) => view.maps = maps,
            LibraryListing::Trash(items) => view.trash = items,
        }
        view
    }
}

fn notice_after(
    action: LibraryAction,
    result: Result<ActionOutcome, LibraryFailure>,
) -> (Option<LibraryNotice>, bool) {
    match result {
        Ok(ActionOutcome::Done) => (None, true),
        Ok(ActionOutcome::RestoredToRoot { name, origin }) => {
            (Some(LibraryNotice::RestoredToRoot { name, origin }), true)
        }
        Err(LibraryFailure::VersionConflict) => (Some(LibraryNotice::VersionConflict), true),
        Err(failure) => (Some(LibraryNotice::ActionFailed { action, failure }), false),
    }
}

#[cfg(test)]
mod tests;
