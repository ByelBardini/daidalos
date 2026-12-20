//! O autosave na tela do editor: o mapa aberto e o estado do salvamento
//! nascem juntos (e renascem no "Recarregar o mapa"), o driver roda numa
//! tarefa da moldura; a saída pelo caminho e o fechamento da janela passam
//! pela guarda que salva antes ou pergunta "Sair sem salvar?". Quando outro
//! processo grava o mapa aberto e não há nada por salvar, ele é relido.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use daidalos_api::library::MapId;
use daidalos_core::document::MapDocument;
use dioxus::prelude::*;

use super::note_events::NoteLink;
use super::save_notice::{LeaveDialog, NoticeAction};
use crate::editor::ObjectImports;
use crate::editor::frame::TitleCrumb;
use crate::editor::map_editing::MapEditing;
use crate::services::{LibraryFailure, LibraryRepository, WindowChromeHandle};
use crate::state::{ExternalChanges, MapAutosave, MapSaveDriver, MapSaveTarget, SaveStatus};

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
    /// O mapa gravado.
    pub map: MapId,
    /// O `doc_version` do documento lido.
    pub doc_version: u64,
    /// "Recarregar o mapa" (depois de um conflito).
    pub on_reload: EventHandler<()>,
    /// "Voltar à biblioteca" (o mapa sumiu).
    pub on_back: EventHandler<()>,
}

/// O salvamento visto pela moldura: o estado, o driver (sem o repositório no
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

/// O id do mapa aberto, para a moldura saber o que reler.
#[derive(Clone, Copy)]
struct OpenedMapId(Signal<MapId>);

/// O mapa em edição e o autosave dele: nascem do `document` e do
/// `doc_version` recebidos e renascem juntos quando eles mudam (o
/// "Recarregar" depois de um conflito); sem documento, `None`. Um documento
/// que chega com mudança por salvar (e o autosave não parou) é ignorado: o
/// conflito aparece ao gravar.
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
        if holds_unsaved(&autosave.peek()) {
            return;
        }
        opened.set(doc_version);
        let next = document.map(|document| reopened(editing.peek().as_ref(), document));
        editing.set(next);
        autosave.set(MapAutosave::new(doc_version.unwrap_or_default(), 0));
    }));
    (editing, autosave)
}

/// O mapa em edição do documento recebido; a camada ativa de antes continua
/// se ainda existe.
fn reopened(previous: Option<&MapEditing>, document: MapDocument) -> MapEditing {
    let mut next = MapEditing::new(document);
    if let Some(layer) = previous.and_then(MapEditing::active_layer) {
        next.set_active_layer(layer);
    }
    next
}

/// Mudança por salvar que um documento novo apagaria; parado (conflito,
/// sumiço) não conta, porque aí o "Recarregar" é o pedido de descartá-la.
fn holds_unsaved(autosave: &MapAutosave) -> bool {
    !autosave.is_clean() && !matches!(autosave.status(), SaveStatus::Stopped(_))
}

/// Se a mudança de fora pede a releitura: o mapa sumiu (`None`) ou passou da
/// versão do autosave, e não há nada por salvar.
fn reloads(found: Option<u64>, autosave: &MapAutosave) -> bool {
    is_behind(found, autosave.doc_version()) && autosave.is_clean()
}

/// O que está no disco passou da versão conhecida, ou sumiu.
fn is_behind(found: Option<u64>, known: u64) -> bool {
    found.is_none_or(|version| version > known)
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

/// O driver, quando o repositório está no contexto (a rota); a
/// cena de carga e os testes da moldura não têm.
fn use_save_driver(
    editing: Signal<Option<MapEditing>>,
    autosave: Signal<MapAutosave>,
    map: Option<&MapId>,
) -> Option<MapSaveDriver> {
    let map = map.cloned();
    let repository = try_use_context::<Arc<dyn LibraryRepository>>();
    let first = map.clone().unwrap_or_else(|| MapId::new(""));
    let mut map_signal = use_signal(move || first);
    use_context_provider(|| OpenedMapId(map_signal));
    use_effect(use_reactive!(|map| {
        if let Some(map) = map.filter(|map| *map_signal.peek() != *map) {
            map_signal.set(map);
        }
    }));
    let driver = use_hook(move || {
        let target = MapSaveTarget {
            map: map_signal,
            editing,
            autosave,
        };
        Some(MapSaveDriver::new(repository?, target))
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
    note: Option<NoteLink>,
}

pub(super) fn use_leave_guard(saving: Option<MapSaving>) -> LeaveGuard {
    let pending = use_signal(|| None);
    let note = use_hook(try_consume_context::<NoteLink>);
    let guard = LeaveGuard {
        pending,
        saving,
        note,
    };
    use_close_hold(guard.clone());
    use_external_changes(guard.clone());
    guard
}

/// Enquanto a moldura existe, o fechamento da janela pergunta à guarda; sem
/// janela no contexto (testes, mockup), nada.
fn use_close_hold(guard: LeaveGuard) {
    let window = try_use_context::<WindowChromeHandle>();
    let closing = window.clone();
    let close = use_callback(move |()| {
        if let Some(window) = &closing {
            window.close_now();
        }
    });
    let hold = use_callback(move |()| guard.holds_close(close));
    let registering = window.clone();
    use_hook(move || {
        if let Some(window) = registering {
            window.hold_close(hold);
        }
    });
    use_drop(move || {
        if let Some(window) = window {
            window.release_close();
        }
    });
}

/// A cada gravação de fora ([`ExternalChanges`]): marca os objetos importados
/// (uma imagem nova não pode sair como ausente) e relê o mapa aberto. Sem o
/// sinal no contexto (testes, mockup, cena de carga), nada.
fn use_external_changes(guard: LeaveGuard) {
    let changes = try_use_context::<ExternalChanges>();
    let imports = try_use_context::<ObjectImports>();
    let opened = try_use_context::<OpenedMapId>();
    let repository = try_use_context::<Arc<dyn LibraryRepository>>();
    let seen = use_hook(|| Rc::new(Cell::new(changes.map(|changes| *changes.0.peek()))));
    let follow = use_callback(move |()| {
        if let Some(ObjectImports(mut imports)) = imports {
            imports += 1;
        }
        if let (Some(opened), Some(repository)) = (opened, repository.clone()) {
            let map = opened.0.peek().clone();
            spawn(follow_external_change(repository, map, guard.clone()));
        }
    });
    use_effect(move || {
        let now = changes.map(|changes| *changes.0.read());
        if seen.replace(now) != now {
            follow.call(());
        }
    });
}

/// Relê o mapa; se ele sumiu ou passou da versão do autosave, grava antes o
/// rascunho de nota (que vira mudança por salvar) e, com tudo salvo, pede o
/// "Recarregar".
async fn follow_external_change(
    repository: Arc<dyn LibraryRepository>,
    map: MapId,
    guard: LeaveGuard,
) {
    let Some(saving) = &guard.saving else { return };
    let found = match repository.get_map(&map).await {
        Ok(found) => Some(found.summary.doc_version),
        Err(LibraryFailure::NotFound) => None,
        Err(failure) => return tracing::warn!(%failure, "cannot read the map changed outside"),
    };
    // A versão é vista antes: gravação em outro mapa não fecha o cartão de nota.
    let behind = is_behind(found, saving.autosave.peek().doc_version());
    if behind && guard.commits_note(saving) && reloads(found, &saving.autosave.peek()) {
        saving.on_reload.call(());
    }
}

impl LeaveGuard {
    /// Grava o rascunho do cartão de nota e avisa o autosave, antes de ele
    /// dizer se há o que salvar; `false` quando o texto não cabe numa nota.
    fn commits_note(&self, saving: &MapSaving) -> bool {
        let Some(note) = self.note else { return true };
        let fits = note.commit();
        if let Some(driver) = &saving.driver {
            driver.edited();
        }
        fits
    }

    /// Os níveis do caminho que saem do mapa passam pela guarda.
    pub(super) fn guard_path(&self, path: Vec<TitleCrumb>) -> Vec<TitleCrumb> {
        path.into_iter()
            .map(|crumb| TitleCrumb {
                on_select: crumb.on_select.map(|leave| self.wrap(leave)),
                label: crumb.label,
            })
            .collect()
    }

    /// Grava já o que falta; `true` (a janela fica) só quando não gravou, e
    /// aí o "Sair sem salvar?" espera com o `close`.
    fn holds_close(&self, close: EventHandler<()>) -> bool {
        let Some(saving) = &self.saving else {
            return false;
        };
        let saved = self.commits_note(saving)
            && match &saving.driver {
                Some(driver) => driver.flush_blocking(),
                None => saving.autosave.peek().is_clean(),
            };
        if !saved {
            let mut pending = self.pending;
            pending.set(Some(close));
        }
        !saved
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
        let mut pending = self.pending;
        if !self.commits_note(saving) {
            return pending.set(Some(leave));
        }
        let (clean, status) = {
            let autosave = saving.autosave.peek();
            (autosave.is_clean(), autosave.status())
        };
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

#[cfg(test)]
mod tests;
