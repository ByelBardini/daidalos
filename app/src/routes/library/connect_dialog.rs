//! O diálogo "Conectar uma IA": a pessoa escolhe a IA que usa e copia o trecho
//! que aponta para este executável com `--mcp` ([`AiClient`]). O app não mexe
//! no arquivo de outro programa: só copia. A cópia passa pelo [`TextClipboard`]
//! do contexto; sem ele, pelo do sistema.

use std::rc::Rc;

use dioxus::prelude::*;

use super::connect_clients::AiClient;
use crate::components::{
    Dialog, FormMessage, FormMessageTone, SecondaryButton, SecondaryButtonSize,
};
use crate::i18n::{Translator, use_translator};
use crate::services::{SystemClipboard, TextClipboard};

/// A última cópia pedida: de qual IA e se deu certo.
type CopyOutcome = Option<(AiClient, bool)>;

/// O diálogo. Sem `exe_path` ele diz que não achou o programa.
#[component]
pub(super) fn ConnectDialog(exe_path: Option<String>, on_close: EventHandler<()>) -> Element {
    let translator = use_translator();
    rsx! {
        Dialog {
            title_id: "connect-ai",
            title: translator.tr("connect-title"),
            description: translator.tr("connect-description"),
            on_close,
            if let Some(exe_path) = exe_path {
                ClientSnippet { exe_path }
            } else {
                FormMessage {
                    tone: FormMessageTone::Error,
                    text: translator.tr("connect-program-missing"),
                }
            }
            div { class: "dialog__actions",
                SecondaryButton {
                    label: translator.tr("connect-close"),
                    onclick: move |_| on_close.call(()),
                }
            }
        }
    }
}

/// O seletor e o trecho da IA escolhida; trocar de IA apaga o aviso da cópia.
#[component]
fn ClientSnippet(exe_path: String) -> Element {
    let mut client = use_signal(|| AiClient::ClaudeCode);
    let mut outcome = use_signal(|| None::<(AiClient, bool)>);
    let copy = use_copy(outcome);
    rsx! {
        ClientPicker {
            chosen: client(),
            on_pick: move |picked| {
                client.set(picked);
                outcome.set(None);
            },
        }
        SnippetSection { client: client(), exe_path, outcome: outcome(), copy }
    }
}

/// Escreve o trecho na área de transferência e guarda o resultado em `outcome`.
fn use_copy(mut outcome: Signal<CopyOutcome>) -> Callback<(AiClient, String)> {
    let clipboard = use_hook(clipboard_port);
    use_callback(move |(client, text): (AiClient, String)| {
        let written = clipboard.write(text);
        spawn(async move {
            let result = written.await;
            if let Err(error) = &result {
                tracing::warn!(%error, "clipboard write failed");
            }
            outcome.set(Some((client, result.is_ok())));
        });
    })
}

/// A porta do contexto ou, sem ela, a do sistema.
fn clipboard_port() -> Rc<dyn TextClipboard> {
    try_consume_context::<Rc<dyn TextClipboard>>().unwrap_or_else(|| Rc::new(SystemClipboard))
}

#[component]
fn ClientPicker(chosen: AiClient, on_pick: EventHandler<AiClient>) -> Element {
    let translator = use_translator();
    rsx! {
        label { class: "sort-select",
            {translator.tr("connect-client-label")}
            select {
                oninput: move |event: FormEvent| {
                    if let Some(picked) = AiClient::from_value(&event.value()) {
                        on_pick.call(picked);
                    }
                },
                for client in AiClient::ALL {
                    option {
                        key: "{client.value()}",
                        value: client.value(),
                        selected: client == chosen,
                        {translator.tr(client.label_key())}
                    }
                }
            }
        }
    }
}

#[component]
fn SnippetSection(
    client: AiClient,
    exe_path: String,
    outcome: CopyOutcome,
    copy: Callback<(AiClient, String)>,
) -> Element {
    let translator = use_translator();
    let text = client.snippet(&exe_path, &translator);
    let copied = text.clone();
    let message = outcome
        .filter(|(asked, _)| *asked == client)
        .map(|(_, done)| copy_message(&translator, done));
    rsx! {
        section { class: "connect-snippet",
            p { class: "dialog__text", {translator.tr(client.step_key())} }
            pre { class: "mono connect-snippet__code", "{text}" }
            div {
                SecondaryButton {
                    label: translator.tr("connect-copy"),
                    size: SecondaryButtonSize::Small,
                    onclick: move |_| copy.call((client, copied.clone())),
                }
            }
            if let Some((tone, message)) = message {
                FormMessage { tone, text: message }
            }
        }
    }
}

fn copy_message(translator: &Translator, done: bool) -> (FormMessageTone, String) {
    if done {
        (FormMessageTone::Neutral, translator.tr("connect-copied"))
    } else {
        (FormMessageTone::Error, translator.tr("connect-copy-failed"))
    }
}

#[cfg(test)]
mod tests;
