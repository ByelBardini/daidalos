//! O aviso do salvamento no topo do viewport (falha, sem conexão, grande
//! demais, conflito, sumiço) e o diálogo "Sair sem salvar?".

use dioxus::prelude::*;

use crate::components::{
    Dialog, FormMessage, FormMessageTone, PrimaryButton, PrimaryButtonKind, SecondaryButton,
    SecondaryButtonSize,
};
use crate::i18n::{MessageArg, Translator, use_translator};
use crate::state::{FailReason, SaveStatus, StopReason};

/// O botão do aviso.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NoticeAction {
    /// "Tentar agora": salva sem esperar a próxima tentativa.
    Retry,
    /// "Recarregar o mapa": lê de novo a versão do server.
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
        SaveStatus::Failed { retry, reason } => Some(failure_content(
            translator,
            retry.map(|plan| plan.after.as_secs()),
            reason,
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

fn failure_content(
    translator: &Translator,
    retry_secs: Option<u64>,
    reason: FailReason,
) -> (String, Option<NoticeAction>) {
    match reason {
        FailReason::Offline => (
            translator.tr("editor-save-offline"),
            Some(NoticeAction::Retry),
        ),
        FailReason::TooLarge => (translator.tr("editor-save-too-large"), None),
        FailReason::Server => {
            let seconds = retry_secs.map_or(0, |secs| u32::try_from(secs).unwrap_or(u32::MAX));
            let args = [("seconds", MessageArg::from(seconds))];
            let text = translator.tr_with("editor-save-server", &args);
            (text, Some(NoticeAction::Retry))
        }
    }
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

/// "Sair sem salvar?": as mudanças em `map_name` não chegaram ao server.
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
