//! O autosave na tela do editor: o mapa aberto e o estado do salvamento
//! nascem juntos (e renascem no "Recarregar o mapa"), o driver roda numa
//! tarefa da moldura e a saída pelo caminho ou pelo Sair passa pela guarda
//! que salva antes ou pergunta "Sair sem salvar?".

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use daidalos_api::library::MapId;
use daidalos_core::document::MapDocument;
use dioxus::prelude::*;

use super::save_notice::{LeaveDialog, NoticeAction};
use crate::editor::frame::{TitleBarAccount, TitleCrumb};
use crate::editor::map_editing::MapEditing;
use crate::services::LibraryRepository;
use crate::state::{
    MapAutosave, MapSaveDriver, MapSavePorts, MapSaveTarget, SaveStatus, SessionDriver,
};

/// O que a rota passa ao editor para salvar o mapa aberto: o id, o
/// `doc_version` lido e o que os botões do aviso fazem.
///
/// # Examples
///
/// ```
/// use daidalos_api::library::MapId;
/// use daidalos_app::routes::MapSaveLink;
/// use dioxus::prelude::*;
///
/// fn link(on_reload: EventHandler<()>, on_back: EventHandler<()>) -> MapSaveLink {
///     MapSaveLink { map: MapId::new("m1"), doc_version: 3, on_reload, on_back }
/// }
/// # let _ = link;
/// ```
#[derive(Clone, PartialEq)]
pub struct MapSaveLink {
    /// O mapa no server.
    pub map: MapId,
    /// O `doc_version` do documento lido.
    pub doc_version: u64,
    /// "Recarregar o mapa" (depois de um conflito).
    pub on_reload: EventHandler<()>,
    /// "Voltar à biblioteca" (o mapa sumiu).
    pub on_back: EventHandler<()>,
}

/// O salvamento visto pela moldura: o estado, o driver (sem o server no
/// contexto, nenhum) e os botões do aviso.
#[derive(Clone, PartialEq)]
pub(super) struct MapSaving {
    pub(super) autosave: Signal<MapAutosave>,
    pub(super) driver: Option<MapSaveDriver>,
    pub(super) on_reload: EventHandler<()>,
    pub(super) on_back: EventHandler<()>,
}

impl MapSaving {
    pub(super) fn status(&self) -> SaveStatus {
        self.autosave.read().status()
    }

    /// O clique no botão do aviso.
    pub(super) fn act(&self, action: NoticeAction) {
        match (action, &self.driver) {
            (NoticeAction::Retry, Some(driver)) => driver.retry_now(),
            (NoticeAction::Retry, None) => {}
            (NoticeAction::Reload, _) => self.on_reload.call(()),
            (NoticeAction::Back, _) => self.on_back.call(()),
        }
    }
}

/// O mapa em edição e o autosave dele: nascem do `document` e do
/// `doc_version` recebidos e renascem juntos quando eles mudam (o
/// "Recarregar" depois de um conflito); sem documento, `None`.
pub(super) fn use_opened_map(
    document: Option<&MapDocument>,
    doc_version: Option<u64>,
) -> (Signal<Option<MapEditing>>, Signal<MapAutosave>) {
    let document = document.cloned();
    let initial = document.clone();
    let mut editing = use_signal(move || initial.map(MapEditing::new));
    let mut autosave = use_signal(move || MapAutosave::new(doc_version.unwrap_or_default(), 0));
    let opened = use_hook(|| Rc::new(Cell::new(doc_version)));
    use_effect(use_reactive!(|document, doc_version| {
        // O mesmo documento na mesma versão (a abertura) não apaga o histórico.
        let same = editing.peek().as_ref().map(MapEditing::document) == document.as_ref();
        if same && opened.get() == doc_version {
            return;
        }
        opened.set(doc_version);
        editing.set(document.map(MapEditing::new));
        autosave.set(MapAutosave::new(doc_version.unwrap_or_default(), 0));
    }));
    (editing, autosave)
}

/// O salvamento do mapa aberto: com `link`, o estado e o driver (que roda
/// enquanto a moldura existe e ouve cada revisão); sem ele, `None`.
pub(super) fn use_map_saving(
    editing: Signal<Option<MapEditing>>,
    autosave: Signal<MapAutosave>,
    link: Option<MapSaveLink>,
) -> Option<MapSaving> {
    let driver = use_save_driver(editing, autosave, link.as_ref().map(|link| &link.map));
    use_stop_clears_selection(editing, autosave);
    link.map(|link| MapSaving {
        autosave,
        driver,
        on_reload: link.on_reload,
        on_back: link.on_back,
    })
}

/// O driver, quando o server e a sessão estão no contexto (a rota); a
/// cena de carga e os testes da moldura não têm.
fn use_save_driver(
    editing: Signal<Option<MapEditing>>,
    autosave: Signal<MapAutosave>,
    map: Option<&MapId>,
) -> Option<MapSaveDriver> {
    let map = map.cloned();
    let repository = try_use_context::<Arc<dyn LibraryRepository>>();
    let session = try_use_context::<SessionDriver>();
    let first = map.clone().unwrap_or_else(|| MapId::new(""));
    let mut map_signal = use_signal(move || first);
    use_effect(use_reactive!(|map| {
        if let Some(map) = map.filter(|map| *map_signal.peek() != *map) {
            map_signal.set(map);
        }
    }));
    let driver = use_hook(move || {
        let ports = MapSavePorts {
            repository: repository?,
            session: session?,
        };
        let target = MapSaveTarget {
            map: map_signal,
            editing,
            autosave,
        };
        Some(MapSaveDriver::new(ports, target))
    });
    use_driver_tasks(editing, driver.clone());
    driver
}

/// O laço do driver numa tarefa da moldura e o aviso a cada revisão nova.
fn use_driver_tasks(editing: Signal<Option<MapEditing>>, driver: Option<MapSaveDriver>) {
    let runner = driver.clone();
    use_future(move || {
        let runner = runner.clone();
        async move {
            if let Some(runner) = runner {
                runner.run().await;
            }
        }
    });
    use_effect(move || {
        let opened = editing.read().as_ref().map(MapEditing::revision).is_some();
        if let Some(driver) = driver.as_ref().filter(|_| opened) {
            driver.edited();
        }
    });
}

/// Parado (conflito, sumiço), a seleção sai: a edição travou.
fn use_stop_clears_selection(
    mut editing: Signal<Option<MapEditing>>,
    autosave: Signal<MapAutosave>,
) {
    use_effect(move || {
        if !matches!(autosave.read().status(), SaveStatus::Stopped(_)) {
            return;
        }
        let selected = editing
            .peek()
            .as_ref()
            .is_some_and(|state| !state.selection().is_empty());
        if selected && let Some(state) = editing.write().as_mut() {
            state.clear_selection();
        }
    });
}

/// A guarda da saída: o que sair espera a resposta do "Sair sem salvar?".
#[derive(Clone, PartialEq)]
pub(super) struct LeaveGuard {
    pub(super) pending: Signal<Option<EventHandler<()>>>,
    saving: Option<MapSaving>,
}

pub(super) fn use_leave_guard(saving: Option<MapSaving>) -> LeaveGuard {
    let pending = use_signal(|| None);
    LeaveGuard { pending, saving }
}

impl LeaveGuard {
    /// Os níveis do caminho que saem do mapa passam pela guarda.
    pub(super) fn guard_path(&self, path: Vec<TitleCrumb>) -> Vec<TitleCrumb> {
        path.into_iter()
            .map(|crumb| TitleCrumb {
                on_select: crumb.on_select.map(|leave| self.wrap(leave)),
                label: crumb.label,
            })
            .collect()
    }

    /// O Sair da conta passa pela guarda.
    pub(super) fn guard_account(
        &self,
        account: Option<TitleBarAccount>,
    ) -> Option<TitleBarAccount> {
        account.map(|account| TitleBarAccount {
            on_sign_out: self.wrap(account.on_sign_out),
            username: account.username,
        })
    }

    fn wrap(&self, leave: EventHandler<()>) -> EventHandler<()> {
        let guard = self.clone();
        EventHandler::new(move |()| guard.request(leave))
    }

    /// Limpo → sai; esperando ou salvando → salva já e sai se deu certo;
    /// senão (ou se o salvamento falhar), pergunta.
    fn request(&self, leave: EventHandler<()>) {
        let Some(saving) = &self.saving else {
            return leave.call(());
        };
        let (clean, status) = {
            let autosave = saving.autosave.peek();
            (autosave.is_clean(), autosave.status())
        };
        let mut pending = self.pending;
        if clean {
            return leave.call(());
        }
        let flushing = matches!(status, SaveStatus::Pending | SaveStatus::Saving);
        let Some(driver) = saving.driver.clone().filter(|_| flushing) else {
            return pending.set(Some(leave));
        };
        spawn(async move {
            if driver.flush().await {
                leave.call(());
            } else {
                pending.set(Some(leave));
            }
        });
    }
}

/// O "Sair sem salvar?" enquanto uma saída espera; o nome é o do mapa.
#[component]
pub(super) fn LeavePrompt(guard: LeaveGuard, map_name: String) -> Element {
    let mut pending = guard.pending;
    let Some(leave) = pending() else {
        return rsx! {};
    };
    rsx! {
        LeaveDialog {
            map_name,
            on_stay: move |()| pending.set(None),
            on_leave: move |()| {
                pending.set(None);
                leave.call(());
            },
        }
    }
}
