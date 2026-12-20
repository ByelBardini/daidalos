//! A exportação na moldura: o botão e o Ctrl+E abrem o diálogo, a
//! confirmação entrega uma cópia do mapa ao [`ExportDriver`] e "Marcar área"
//! leva ao mapa até o retângulo ser usado ou cancelado.

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{ExportArea, MapDocument};
use daidalos_core::export::ExportOptions;
use dioxus::core::spawn_forever;
use dioxus::prelude::*;

use super::viewport_pane::AreaMarking;
use crate::editor::export_area_gesture::ExportAreaDraft;
use crate::editor::export_options::{ExportMemory, is_master_image};
use crate::editor::frame::{ExportAreaBarAction, ExportDialog, ExportDialogEvent};
use crate::editor::map_editing::MapEditing;
use crate::editor::navigation_keys::navigation_action;
use crate::editor::pan_gesture::is_pan_key;
use crate::i18n::{MessageArg, Translator, use_translator};
use crate::state::{ExportDriver, ExportStatus};

/// O foco volta à moldura, senão os atalhos morrem com o diálogo.
const FOCUS_FRAME: &str = "document.querySelector('.editor-frame')?.focus();";

/// A exportação vista pela moldura. Sem o `ExportDriver` no contexto (cena de
/// teste, mockup) o botão fica desligado.
#[derive(Clone, Copy)]
pub(super) struct ExportLink {
    editing: Signal<Option<MapEditing>>,
    open: Signal<bool>,
    /// O retângulo em marcação; `None` fora do modo.
    draft: Signal<Option<ExportAreaDraft>>,
    marking: AreaMarking,
    on_bar: Callback<ExportAreaBarAction>,
    /// Salvamento parado: o mapa não muda, então não se marca nem remove.
    stopped: bool,
    available: bool,
    show: Callback<()>,
    on_event: Callback<ExportDialogEvent>,
}

/// Liga o diálogo ao mapa em edição e ao driver do contexto, e deixa o modo de
/// marcar no contexto para o viewport.
pub(super) fn use_export_link(editing: Signal<Option<MapEditing>>, stopped: bool) -> ExportLink {
    let driver = use_hook(try_consume_context::<ExportDriver>);
    let available = driver.is_some();
    let mut open = use_signal(|| false);
    let mut draft = use_signal(|| None::<ExportAreaDraft>);
    let on_bar = use_callback(move |action| {
        let Some(marked) = *draft.peek() else { return };
        if action == ExportAreaBarAction::Confirm {
            let Some(area) = marked.area() else { return };
            if !stopped {
                set_area(editing, Some(area));
            }
        }
        draft.set(None);
        open.set(true);
    });
    let marking = use_context_provider(|| AreaMarking::new(draft, on_bar));
    let show = use_callback(move |()| {
        if available && editing.peek().is_some() {
            open.set(true);
        }
    });
    let translator = use_translator();
    let on_event = use_callback(move |event| {
        let chosen = match event {
            ExportDialogEvent::Export(_) | ExportDialogEvent::ExportLorkarium(_) => Some(event),
            ExportDialogEvent::Close => None,
            ExportDialogEvent::MarkArea => {
                if !stopped {
                    let marked = copy_of_map(editing).and_then(|map| map.export_area());
                    draft.set(Some(ExportAreaDraft::new(marked)));
                    open.set(false);
                    document::eval(FOCUS_FRAME);
                }
                return;
            }
            ExportDialogEvent::ClearArea => {
                if !stopped {
                    set_area(editing, None);
                }
                return;
            }
        };
        open.set(false);
        document::eval(FOCUS_FRAME);
        // A cópia solta o mapa antes do "Salvar como", que prende a thread.
        let map = copy_of_map(editing);
        if let (Some(driver), Some(chosen), Some(map)) = (driver.clone(), chosen, map) {
            // Numa tarefa do app: o "Salvar como" não pode segurar este evento.
            spawn_forever(start_export(driver, translator.clone(), map, chosen));
        }
    });
    ExportLink {
        editing,
        open,
        draft,
        marking,
        on_bar,
        stopped,
        available,
        show,
        on_event,
    }
}

fn copy_of_map(editing: Signal<Option<MapEditing>>) -> Option<MapDocument> {
    let guard = editing.peek();
    guard.as_ref().map(|state| state.document().clone())
}

async fn start_export(
    driver: ExportDriver,
    translator: Translator,
    map: MapDocument,
    chosen: ExportDialogEvent,
) {
    match chosen {
        ExportDialogEvent::Export(options) => {
            let name = suggested_name(&translator, &map, &options);
            driver.start(&map, options, &name).await;
        }
        ExportDialogEvent::ExportLorkarium(options) => {
            let name = map.name().as_str();
            driver.start_lorkarium(&map, options, name).await;
        }
        ExportDialogEvent::MarkArea | ExportDialogEvent::ClearArea | ExportDialogEvent::Close => {}
    }
}

/// O nome do mapa; a imagem do mestre diz no nome o que é.
fn suggested_name(translator: &Translator, map: &MapDocument, options: &ExportOptions) -> String {
    let name = map.name().as_str();
    if !is_master_image(map, options) {
        return name.to_owned();
    }
    let args = [("map", MessageArg::from(name.to_owned()))];
    translator.tr_with("export-master-file", &args)
}

/// Grava a área como um passo de undo; igual à atual, o mapa fica como está.
fn set_area(mut editing: Signal<Option<MapEditing>>, area: Option<ExportArea>) {
    let unchanged = copy_of_map(editing).is_none_or(|map| map.export_area() == area);
    if unchanged {
        return;
    }
    let mut guard = editing.write();
    let Some(state) = guard.as_mut() else { return };
    if let Err(error) = state.execute(EditCommand::SetExportArea { area }) {
        tracing::warn!(%error, "export area refused");
    }
}

/// Ctrl+E, sem Shift, Alt nem Meta.
fn is_export_key(key: &Key, modifiers: Modifiers) -> bool {
    let letter = matches!(key, Key::Character(text) if text.eq_ignore_ascii_case("e"));
    letter && modifiers == Modifiers::CONTROL
}

impl ExportLink {
    /// O clique do "Exportar"; `None` enquanto o mapa não abriu.
    pub(super) fn button(self) -> Option<EventHandler<()>> {
        let free = self.draft.read().is_none();
        let ready = self.available && free && self.editing.read().is_some();
        ready.then_some(self.show)
    }

    /// Fica com a tecla que não é do editor: o Ctrl+E; com o diálogo aberto,
    /// todas; marcando a área, todas menos as que movem a vista. Os campos de
    /// texto param o evento antes de ele chegar aqui.
    pub(super) fn takes_key(self, event: &KeyboardEvent) -> bool {
        let (key, modifiers) = (event.key(), event.modifiers());
        if self.draft.peek().is_some() {
            return self.takes_marking_key(event);
        }
        if *self.open.peek() {
            // Ctrl+= e Ctrl+− dariam zoom no WebView2.
            let zooms =
                modifiers.ctrl() && navigation_action(&key, event.code(), modifiers).is_some();
            if zooms {
                event.prevent_default();
            }
            return true;
        }
        if !is_export_key(&key, modifiers) {
            return false;
        }
        // Ctrl+E abriria a busca do WebView2.
        event.prevent_default();
        self.show.call(());
        true
    }

    /// Enter usa a área e Esc desiste; setas, zoom e espaço seguem ao editor.
    fn takes_marking_key(self, event: &KeyboardEvent) -> bool {
        let (key, modifiers) = (event.key(), event.modifiers());
        if key == Key::Escape {
            self.marking.escape();
        } else if key == Key::Enter {
            // Senão o Enter também apertaria o botão em foco.
            event.prevent_default();
            self.on_bar.call(ExportAreaBarAction::Confirm);
        } else if navigation_action(&key, event.code(), modifiers).is_some() || is_pan_key(&key) {
            return false;
        } else if modifiers.ctrl() {
            // Ctrl+E e Ctrl+D são atalhos do WebView2.
            event.prevent_default();
        }
        true
    }

    /// O diálogo, quando aberto.
    pub(super) fn dialog(self) -> Option<Element> {
        if !(self.open)() {
            return None;
        }
        let map = copy_of_map(self.editing)?;
        let locked = self.stopped;
        Some(rsx! { ExportDialogHost { map, locked, on_event: self.on_event } })
    }
}

/// O diálogo com a memória da sessão e o "ocupado" da exportação em andamento.
#[component]
fn ExportDialogHost(
    map: MapDocument,
    locked: bool,
    on_event: Callback<ExportDialogEvent>,
) -> Element {
    let memory = try_use_context::<Signal<ExportMemory>>();
    let status = try_use_context::<Signal<ExportStatus>>();
    let memory = memory.map_or_else(ExportMemory::default, |memory| *memory.peek());
    let busy = status.is_some_and(|status| matches!(*status.read(), ExportStatus::Running { .. }));
    rsx! { ExportDialog { map, memory, busy, locked, on_event } }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_control_e_asks_to_export() {
        let lower = Key::Character("e".to_owned());
        assert!(is_export_key(&lower, Modifiers::CONTROL));
        assert!(is_export_key(
            &Key::Character("E".to_owned()),
            Modifiers::CONTROL
        ));
        for modifiers in [
            Modifiers::empty(),
            Modifiers::CONTROL | Modifiers::SHIFT,
            Modifiers::CONTROL | Modifiers::ALT,
        ] {
            assert!(!is_export_key(&lower, modifiers), "{modifiers:?}");
        }
        assert!(!is_export_key(
            &Key::Character("r".to_owned()),
            Modifiers::CONTROL
        ));
    }
}
