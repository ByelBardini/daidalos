//! O aviso do salvamento no topo do viewport (falha, conflito, sumiço), o texto da recusa de vértice do rodapé e o
//! diálogo "Sair sem salvar?".

use daidalos_core::document::OpeningKind;
use dioxus::prelude::*;

use crate::components::{
    Dialog, FormMessage, FormMessageTone, PrimaryButton, PrimaryButtonKind, SecondaryButton,
    SecondaryButtonSize,
};
use crate::editor::vertex_editing::VertexRefusal;
use crate::i18n::{MessageArg, Translator, use_translator};
use crate::state::{SaveStatus, StopReason};

fn kind_arg(kind: OpeningKind) -> (&'static str, MessageArg) {
    let name = match kind {
        OpeningKind::Door => "door",
        OpeningKind::Window => "window",
    };
    ("kind", MessageArg::from(name))
}

/// O texto do rodapé para a edição de vértice recusada.
pub(super) fn vertex_refusal_text(translator: &Translator, refusal: VertexRefusal) -> String {
    let rounded = |cells: f32| MessageArg::from((cells * 100.0).round() / 100.0);
    match refusal {
        VertexRefusal::DoesNotFit {
            kind,
            needed,
            length,
        } => {
            let args = [
                kind_arg(kind),
                ("needed", rounded(needed)),
                ("length", rounded(length)),
            ];
            translator.tr_with("editor-vertex-does-not-fit", &args)
        }
        VertexRefusal::CrossesOpening { kind } => {
            translator.tr_with("editor-vertex-crosses", &[kind_arg(kind)])
        }
        VertexRefusal::HoldsOpening { kind } => {
            translator.tr_with("editor-vertex-holds", &[kind_arg(kind)])
        }
        VertexRefusal::TooFewPoints { needed } => {
            let args = [("needed", MessageArg::from(needed))];
            translator.tr_with("editor-vertex-too-few", &args)
        }
        VertexRefusal::Invalid => translator.tr("editor-vertex-invalid"),
    }
}

/// O botão do aviso.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NoticeAction {
    /// "Tentar agora": salva sem esperar a próxima tentativa.
    Retry,
    /// "Recarregar o mapa": lê de novo a versão gravada.
    Reload,
    /// "Voltar à biblioteca": o mapa sumiu.
    Back,
}

impl NoticeAction {
    const fn label_key(self) -> &'static str {
        match self {
            Self::Retry => "editor-save-retry",
            Self::Reload => "editor-save-reload",
            Self::Back => "editor-back-to-library",
        }
    }
}

/// O texto do aviso de cada estado e o botão dele; sem aviso, `None`.
fn notice_content(
    translator: &Translator,
    status: SaveStatus,
) -> Option<(String, Option<NoticeAction>)> {
    match status {
        SaveStatus::Saved | SaveStatus::Pending | SaveStatus::Saving => None,
        SaveStatus::Failed { retry } => Some((
            failure_text(translator, retry.after.as_secs()),
            Some(NoticeAction::Retry),
        )),
        SaveStatus::Stopped(StopReason::Conflict) => Some((
            translator.tr("editor-save-conflict"),
            Some(NoticeAction::Reload),
        )),
        SaveStatus::Stopped(StopReason::Gone) => {
            Some((translator.tr("editor-save-gone"), Some(NoticeAction::Back)))
        }
    }
}

fn failure_text(translator: &Translator, retry_secs: u64) -> String {
    let seconds = u32::try_from(retry_secs).unwrap_or(u32::MAX);
    let args = [("seconds", MessageArg::from(seconds))];
    translator.tr_with("editor-save-storage", &args)
}

/// O aviso em linha no topo do viewport (`div.editor-notice`): a mensagem de
/// erro do estado e o botão pequeno dele. Salvo, esperando ou salvando: nada.
#[component]
pub(super) fn SaveNotice(status: SaveStatus, on_action: EventHandler<NoticeAction>) -> Element {
    let translator = use_translator();
    let Some((text, action)) = notice_content(&translator, status) else {
        return rsx! {};
    };
    rsx! {
        div {
            class: "editor-notice",
            // O clique no aviso não pode começar seleção nem traço no viewport.
            onmousedown: move |event| event.stop_propagation(),
            FormMessage { tone: FormMessageTone::Error, text }
            if let Some(action) = action {
                SecondaryButton {
                    label: translator.tr(action.label_key()),
                    size: SecondaryButtonSize::Small,
                    onclick: move |_| on_action.call(action),
                }
            }
        }
    }
}

/// "Sair sem salvar?": as mudanças em `map_name` não foram gravadas.
/// "Ficar no mapa" (e Esc) chamam `on_stay`; "Sair sem salvar", `on_leave`.
#[component]
pub(super) fn LeaveDialog(
    map_name: String,
    on_stay: EventHandler<()>,
    on_leave: EventHandler<()>,
) -> Element {
    let translator = use_translator();
    let text = translator.tr_with("editor-leave-text", &[("name", MessageArg::from(map_name))]);
    rsx! {
        Dialog {
            title_id: "editor-leave-title",
            title: translator.tr("editor-leave-title"),
            description: text,
            alert: true,
            on_close: on_stay,
            div { class: "dialog__actions",
                SecondaryButton {
                    label: translator.tr("editor-leave-stay"),
                    onclick: move |_| on_stay.call(()),
                }
                PrimaryButton {
                    label: translator.tr("editor-leave-confirm"),
                    kind: PrimaryButtonKind::Button,
                    inline: true,
                    destructive: true,
                    onclick: move |_| on_leave.call(()),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
