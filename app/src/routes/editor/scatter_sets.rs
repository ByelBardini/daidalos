//! Os conjuntos da Dispersão ligados ao store: lê a lista, guarda o escolhido,
//! aplica no pincel, grava o que o painel pede e devolve a ele as falhas. Sem
//! store no contexto o painel não mostra conjuntos.

use std::sync::Arc;

use dioxus::prelude::*;

use super::viewport_pane::ScatterToolState;
use crate::editor::frame::{ScatterSetEvent, ScatterSetsProblem, ScatterSetsView};
use crate::services::{ScatterSet, ScatterSetName, ScatterSetStore};

/// A lista como o store a devolveu, o escolhido e a falha a mostrar.
#[derive(Default)]
struct SetShelf {
    sets: Vec<ScatterSet>,
    chosen: Option<ScatterSetName>,
    problem: Option<ScatterSetsProblem>,
}

impl SetShelf {
    fn find(&self, name: Option<&ScatterSetName>) -> Option<&ScatterSet> {
        let name = name?;
        self.sets.iter().find(|set| set.name() == name)
    }

    /// Relê a lista; `written` diz se o último pedido deu certo.
    fn refresh(&mut self, store: &dyn ScatterSetStore, written: bool) {
        match store.list() {
            Ok(sets) => {
                self.sets = sets;
                self.problem = (!written).then_some(ScatterSetsProblem::NotSaved);
            }
            Err(error) => {
                tracing::warn!(%error, "scatter sets not listed");
                self.problem = Some(ScatterSetsProblem::Unreadable);
            }
        }
    }

    /// Atende o pedido do painel; a falha fica no log e na tela.
    fn handle(
        &mut self,
        store: &dyn ScatterSetStore,
        painting: ScatterToolState,
        event: ScatterSetEvent,
    ) {
        let done = self.answer(store, painting, event);
        let written = done.is_ok();
        match done {
            Ok(chosen) => self.chosen = chosen,
            Err(reason) => tracing::warn!(%reason, "scatter set not written"),
        }
        self.refresh(store, written);
    }

    /// Aplica a escolha ou grava; devolve o escolhido depois do pedido.
    fn answer(
        &self,
        store: &dyn ScatterSetStore,
        painting: ScatterToolState,
        event: ScatterSetEvent,
    ) -> Result<Option<ScatterSetName>, String> {
        let ScatterSetEvent::Pick(name) = event else {
            return write(store, painting, self.chosen.clone(), event);
        };
        if let Some(set) = self.find(name.as_ref()) {
            painting.apply(set);
        }
        Ok(name)
    }
}

/// Grava o pincel com o nome `name`, que passa a ser o escolhido.
fn save(
    store: &dyn ScatterSetStore,
    painting: ScatterToolState,
    name: ScatterSetName,
) -> Result<Option<ScatterSetName>, String> {
    let set = painting
        .as_set(name.clone())
        .map_err(|error| error.to_string())?;
    store.save(set).map_err(|error| error.to_string())?;
    Ok(Some(name))
}

/// Faz a gravação pedida e devolve o escolhido depois dela.
fn write(
    store: &dyn ScatterSetStore,
    painting: ScatterToolState,
    chosen: Option<ScatterSetName>,
    event: ScatterSetEvent,
) -> Result<Option<ScatterSetName>, String> {
    let done = match event {
        ScatterSetEvent::Pick(name) => return Ok(name),
        ScatterSetEvent::SaveNew(name) => return save(store, painting, name),
        ScatterSetEvent::SaveChanges => {
            return chosen.map_or(Ok(None), |name| save(store, painting, name));
        }
        ScatterSetEvent::Rename { from, to } => store.rename(&from, to.clone()).map(|()| Some(to)),
        ScatterSetEvent::Remove(name) => store.remove(&name).map(|()| None),
    };
    done.map_err(|error| error.to_string())
}

/// O que a moldura usa dos conjuntos.
#[derive(Clone, Copy)]
pub(super) struct ScatterSetsLink {
    shelf: Signal<SetShelf>,
    painting: ScatterToolState,
    stored: bool,
    /// Atende o que o painel pediu.
    pub(super) apply: Callback<ScatterSetEvent>,
}

impl ScatterSetsLink {
    /// O que o painel mostra; `None` sem store.
    pub(super) fn view(self) -> Option<ScatterSetsView> {
        if !self.stored {
            return None;
        }
        let listed = self.shelf.read();
        let chosen = listed.find(listed.chosen.as_ref());
        Some(ScatterSetsView {
            names: listed.sets.iter().map(|set| set.name().clone()).collect(),
            chosen: chosen.map(|set| set.name().clone()),
            changed: chosen.is_some_and(|set| self.painting.is_changed_from(set)),
            problem: listed.problem,
        })
    }
}

/// Lê os conjuntos ao abrir o editor.
pub(super) fn use_scatter_sets(painting: ScatterToolState) -> ScatterSetsLink {
    let store = use_hook(try_consume_context::<Arc<dyn ScatterSetStore>>);
    let stored = store.is_some();
    let mut shelf = use_signal(|| {
        let mut shelf = SetShelf::default();
        if let Some(store) = store.as_deref() {
            shelf.refresh(store, true);
        }
        shelf
    });
    let apply = use_callback(move |event| {
        if let Some(store) = store.as_deref() {
            shelf.write().handle(store, painting, event);
        }
    });
    ScatterSetsLink {
        shelf,
        painting,
        stored,
        apply,
    }
}
