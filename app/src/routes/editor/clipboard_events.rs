//! Ctrl+C, X, V e D ligados à tela: a área de transferência (a da raiz, que
//! sobrevive à troca de mapa, ou uma local), o destino do colado e a recusa que
//! o rodapé mostra até a próxima tecla ou clique.

use std::sync::Arc;

use dioxus::prelude::*;

use super::note_events::NoteLink;
use super::view_state::ViewState;
use crate::editor::clipboard::{
    Clipboard, CopyRefusal, Paste, PasteRefusal, PasteSelection, Placement, copy, cut, paste,
};
use crate::editor::map_editing::{LayerKind, MapEditing};
use crate::editor::tool::EditorTool;
use crate::i18n::{MessageArg, Translator};
use crate::services::IdSource;

/// O deslocamento do Ctrl+D, em células.
const DUPLICATE_OFFSET: f32 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shortcut {
    Copy,
    Cut,
    Paste,
    Duplicate,
}

impl Shortcut {
    /// Ctrl+C, X, V ou D, sem Alt nem Meta, com a letra em qualquer caixa.
    fn from_key(key: &Key, modifiers: Modifiers) -> Option<Self> {
        let Key::Character(text) = key else {
            return None;
        };
        let alone = !modifiers.intersects(Modifiers::ALT | Modifiers::META);
        if !alone || !modifiers.contains(Modifiers::CONTROL) {
            return None;
        }
        match text.to_ascii_lowercase().as_str() {
            "c" => Some(Self::Copy),
            "x" => Some(Self::Cut),
            "v" => Some(Self::Paste),
            "d" => Some(Self::Duplicate),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Refusal {
    Copy(CopyRefusal),
    Paste(PasteRefusal),
}

impl Refusal {
    fn text(self, translator: &Translator) -> String {
        let key = match self {
            Self::Copy(CopyRefusal::ManyOpenings { .. }) => "editor-copy-many-openings",
            Self::Paste(PasteRefusal::NoLayer(kind)) => return no_layer_text(translator, kind),
            Self::Paste(PasteRefusal::NoWall) => "editor-paste-no-wall",
            Self::Paste(PasteRefusal::NoRoom) => "editor-paste-no-room",
            Self::Paste(PasteRefusal::OutOfWorld | PasteRefusal::Nothing) => {
                "editor-paste-out-of-world"
            }
        };
        translator.tr(key)
    }
}

fn no_layer_text(translator: &Translator, kind: LayerKind) -> String {
    let kind = match kind {
        LayerKind::Floor => "floor",
        LayerKind::Walls => "walls",
        LayerKind::Objects => "objects",
        LayerKind::Lighting => "lighting",
        LayerKind::Notes => "notes",
    };
    translator.tr_with("editor-paste-no-layer", &[("kind", MessageArg::from(kind))])
}

/// Os sinais da moldura que os atalhos leem e mudam.
#[derive(Clone, Copy)]
pub(super) struct ClipboardTargets {
    pub(super) editing: Signal<Option<MapEditing>>,
    pub(super) view: ViewState,
    pub(super) snap_on: Signal<bool>,
    pub(super) active: Signal<EditorTool>,
    pub(super) note_link: NoteLink,
}

#[derive(Clone, Copy)]
pub(super) struct ClipboardKeys {
    on: ClipboardTargets,
    clipboard: Signal<Clipboard>,
    ids: Signal<Option<Arc<dyn IdSource>>>,
    refusal: Signal<Option<Refusal>>,
}

/// A área de transferência do contexto; sem ela (testes, mockup), uma local.
pub(super) fn use_clipboard(on: &ClipboardTargets) -> ClipboardKeys {
    let shared = use_hook(try_consume_context::<Signal<Clipboard>>);
    let local = use_signal(Clipboard::default);
    ClipboardKeys {
        on: *on,
        clipboard: shared.unwrap_or(local),
        ids: use_signal(try_consume_context::<Arc<dyn IdSource>>),
        refusal: use_signal(|| None),
    }
}

impl ClipboardKeys {
    /// Atende o atalho; devolve se o editor usou a tecla. Qualquer tecla tira
    /// a recusa do rodapé. Com o salvamento parado (`stopped`), só copia.
    pub(super) fn takes_key(&self, event: &KeyboardEvent, stopped: bool) -> bool {
        self.dismiss();
        let Some(shortcut) = Shortcut::from_key(&event.key(), event.modifiers()) else {
            return false;
        };
        // Ctrl+D abriria os favoritos do WebView2, mesmo sem o que duplicar.
        if shortcut == Shortcut::Duplicate {
            event.prevent_default();
        }
        let used = match shortcut {
            Shortcut::Copy => self.copy(),
            _ if stopped => false,
            Shortcut::Cut => self.cut(),
            Shortcut::Paste => self.paste(),
            Shortcut::Duplicate => self.duplicate(),
        };
        if used {
            event.prevent_default();
        }
        used
    }

    /// Tira a recusa do rodapé.
    pub(super) fn dismiss(&self) {
        let mut slot = self.refusal;
        if slot.peek().is_some() {
            slot.set(None);
        }
    }

    /// O texto da recusa em curso.
    pub(super) fn refusal_text(&self, translator: &Translator) -> Option<String> {
        (self.refusal)().map(|refusal| refusal.text(translator))
    }

    fn refuse(&self, refusal: Refusal) -> bool {
        let mut slot = self.refusal;
        slot.set(Some(refusal));
        true
    }

    fn copy(&self) -> bool {
        let found = self.on.editing.peek().as_ref().map(copy);
        match found {
            Some(Ok(Some(copied))) => {
                let mut clipboard = self.clipboard;
                clipboard.set(copied);
                true
            }
            Some(Err(refusal)) => self.refuse(Refusal::Copy(refusal)),
            Some(Ok(None)) | None => false,
        }
    }

    fn cut(&self) -> bool {
        let found = self.on.editing.peek().as_ref().map(cut);
        match found {
            Some(Ok(Some((copied, command)))) => {
                let mut clipboard = self.clipboard;
                clipboard.set(copied);
                if let Some(state) = self.on.editing.clone().write().as_mut()
                    && let Err(error) = state.execute(command)
                {
                    tracing::warn!(%error, "cut refused");
                }
                true
            }
            Some(Err(refusal)) => self.refuse(Refusal::Copy(refusal)),
            Some(Ok(None)) | None => false,
        }
    }

    /// Cola no ponto do cursor (ou no centro da vista), com o snap do rodapé.
    fn paste(&self) -> bool {
        let Some(at) = self.on.view.paste_point() else {
            return false;
        };
        let snap = *self.on.snap_on.peek();
        match self.pasted(&self.clipboard.peek(), Placement::Centered { at, snap }) {
            None | Some(Err(PasteRefusal::Nothing)) => false,
            Some(Err(refusal)) => self.refuse(Refusal::Paste(refusal)),
            Some(Ok(pasted)) => {
                self.select_tool_for(&pasted.select);
                self.apply(pasted);
                true
            }
        }
    }

    /// Duplica formas, paredes e notas sem passar pela área de transferência;
    /// objetos, luzes e áreas seguem na barra da seleção.
    fn duplicate(&self) -> bool {
        let copied = self.on.editing.peek().as_ref().map(copy);
        let Some(Ok(Some(copied))) = copied else {
            return false;
        };
        let duplicable = matches!(
            copied,
            Clipboard::Shapes(_) | Clipboard::Walls(_) | Clipboard::Note(_)
        );
        if !duplicable {
            return false;
        }
        let offset = Placement::Offset(DUPLICATE_OFFSET, DUPLICATE_OFFSET);
        match self.pasted(&copied, offset) {
            None => false,
            Some(Err(refusal)) => self.refuse(Refusal::Paste(refusal)),
            Some(Ok(pasted)) => {
                self.apply(pasted);
                true
            }
        }
    }

    fn pasted(
        &self,
        copied: &Clipboard,
        placement: Placement,
    ) -> Option<Result<Paste, PasteRefusal>> {
        let ids = self.ids.peek().clone()?;
        let editing = self.on.editing.peek();
        let state = editing.as_ref()?;
        Some(paste(copied, state, placement, ids.as_ref()))
    }

    /// Colar leva à Selecionar; a nota atravessa a troca de ferramenta.
    fn select_tool_for(&self, select: &PasteSelection) {
        let mut active = self.on.active;
        if *active.peek() == EditorTool::Select {
            return;
        }
        if let PasteSelection::Note(id) = select {
            self.on.note_link.keep_through_the_tool_switch(*id);
        }
        active.set(EditorTool::Select);
    }

    fn apply(&self, pasted: Paste) {
        let mut editing = self.on.editing;
        if let Some(state) = editing.write().as_mut()
            && let Err(error) = pasted.apply(state)
        {
            tracing::warn!(%error, "paste refused");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Translator;

    fn key(text: &str, modifiers: Modifiers) -> Option<Shortcut> {
        Shortcut::from_key(&Key::Character(text.to_owned()), modifiers)
    }

    #[test]
    fn only_control_without_alt_or_meta_makes_a_shortcut() {
        let ctrl = Modifiers::CONTROL;
        assert_eq!(key("C", ctrl | Modifiers::SHIFT), Some(Shortcut::Copy));
        assert_eq!(key("x", ctrl), Some(Shortcut::Cut));
        assert_eq!(key("v", ctrl), Some(Shortcut::Paste));
        assert_eq!(key("d", ctrl), Some(Shortcut::Duplicate));
        assert_eq!(key("v", Modifiers::empty()), None);
        assert_eq!(key("c", ctrl | Modifiers::ALT), None);
        assert_eq!(key("c", Modifiers::META), None);
        assert_eq!(key("z", ctrl), None);
    }

    #[test]
    fn every_refusal_has_its_footer_text() {
        let translator = Translator::pt_br().expect("the embedded pt-BR files load");
        let layer = |kind| Refusal::Paste(PasteRefusal::NoLayer(kind)).text(&translator);
        for (kind, name) in [
            (LayerKind::Floor, "chão"),
            (LayerKind::Walls, "paredes"),
            (LayerKind::Objects, "objetos"),
            (LayerKind::Lighting, "iluminação"),
            (LayerKind::Notes, "notas"),
        ] {
            let expected = format!("Nada colado: não há camada de {name} visível e destravada.");
            assert_eq!(layer(kind), expected);
        }
        let texts = [
            (
                Refusal::Paste(PasteRefusal::NoWall),
                "Passe o cursor sobre uma parede para colar a porta ou janela.",
            ),
            (
                Refusal::Paste(PasteRefusal::NoRoom),
                "A porta ou janela não cabe nesse trecho.",
            ),
            (
                Refusal::Copy(CopyRefusal::ManyOpenings { count: 2 }),
                "Copie uma porta ou janela por vez.",
            ),
            (
                Refusal::Paste(PasteRefusal::OutOfWorld),
                "Nada colado: ficaria fora do mapa.",
            ),
        ];
        for (refusal, text) in texts {
            assert_eq!(refusal.text(&translator), text);
        }
    }
}
