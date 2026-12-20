//! O diálogo "Conectar ao Claude": o comando do Claude Code e a configuração do
//! Claude Desktop que apontam para este executável com `--mcp`. O app não mexe
//! no arquivo de outro programa: só copia. A cópia passa pelo [`TextClipboard`]
//! do contexto; sem ele, pelo do webview.

use std::rc::Rc;

use dioxus::prelude::*;

use crate::components::{
    Dialog, FormMessage, FormMessageTone, SecondaryButton, SecondaryButtonSize,
};
use crate::i18n::{Translator, use_translator};
use crate::services::{TextClipboard, WebviewClipboard};

/// Qual dos dois trechos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Snippet {
    Code,
    Desktop,
}

impl Snippet {
    const fn title_key(self) -> &'static str {
        match self {
            Self::Code => "connect-code-title",
            Self::Desktop => "connect-desktop-title",
        }
    }

    const fn step_key(self) -> &'static str {
        match self {
            Self::Code => "connect-code-step",
            Self::Desktop => "connect-desktop-step",
        }
    }

    const fn button_key(self) -> &'static str {
        match self {
            Self::Code => "connect-code-copy",
            Self::Desktop => "connect-desktop-copy",
        }
    }

    const fn copied_key(self) -> &'static str {
        match self {
            Self::Code => "connect-code-copied",
            Self::Desktop => "connect-desktop-copied",
        }
    }

    fn text(self, exe_path: &str) -> String {
        match self {
            Self::Code => claude_code_command(exe_path),
            Self::Desktop => claude_desktop_config(exe_path),
        }
    }
}

/// A última cópia pedida e se ela deu certo.
type CopyOutcome = Option<(Snippet, bool)>;

fn claude_code_command(exe_path: &str) -> String {
    format!("claude mcp add --scope user daidalos -- \"{exe_path}\" --mcp")
}

/// O bloco `mcpServers`; o caminho sai como string JSON (barras e aspas
/// escapadas).
fn claude_desktop_config(exe_path: &str) -> String {
    let command = serde_json::Value::from(exe_path);
    format!(
        "{{\n  \"mcpServers\": {{\n    \"daidalos\": {{\n      \"command\": {command},\n      \
         \"args\": [\"--mcp\"]\n    }}\n  }}\n}}"
    )
}

/// O diálogo. Sem `exe_path` ele diz que não achou o programa.
#[component]
pub(super) fn ConnectDialog(exe_path: Option<String>, on_close: EventHandler<()>) -> Element {
    let translator = use_translator();
    rsx! {
        Dialog {
            title_id: "connect-claude",
            title: translator.tr("connect-title"),
            description: translator.tr("connect-description"),
            on_close,
            if let Some(exe_path) = exe_path {
                Snippets { exe_path }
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

#[component]
fn Snippets(exe_path: String) -> Element {
    let clipboard = use_hook(clipboard_port);
    let mut outcome = use_signal(|| None::<(Snippet, bool)>);
    let copy = use_callback(move |(snippet, text): (Snippet, String)| {
        let written = clipboard.write(text);
        spawn(async move {
            let result = written.await;
            if let Err(error) = &result {
                tracing::warn!(%error, "clipboard write failed");
            }
            outcome.set(Some((snippet, result.is_ok())));
        });
    });
    rsx! {
        div { class: "connect-snippets",
            for snippet in [Snippet::Code, Snippet::Desktop] {
                SnippetSection {
                    snippet,
                    text: snippet.text(&exe_path),
                    outcome: outcome(),
                    copy,
                }
            }
        }
    }
}

/// A porta do contexto ou, sem ela, a do webview.
fn clipboard_port() -> Rc<dyn TextClipboard> {
    try_consume_context::<Rc<dyn TextClipboard>>().unwrap_or_else(|| Rc::new(WebviewClipboard))
}

#[component]
fn SnippetSection(
    snippet: Snippet,
    text: String,
    outcome: CopyOutcome,
    copy: Callback<(Snippet, String)>,
) -> Element {
    let translator = use_translator();
    let copied = text.clone();
    let message = outcome
        .filter(|(asked, _)| *asked == snippet)
        .map(|(_, done)| copy_message(&translator, snippet, done));
    rsx! {
        section { class: "connect-snippet",
            h3 { class: "panel-section__title", {translator.tr(snippet.title_key())} }
            p { class: "dialog__text", {translator.tr(snippet.step_key())} }
            pre { class: "mono connect-snippet__code", "{text}" }
            div {
                SecondaryButton {
                    label: translator.tr(snippet.button_key()),
                    size: SecondaryButtonSize::Small,
                    onclick: move |_| copy.call((snippet, copied.clone())),
                }
            }
            if let Some((tone, message)) = message {
                FormMessage { tone, text: message }
            }
        }
    }
}

fn copy_message(
    translator: &Translator,
    snippet: Snippet,
    done: bool,
) -> (FormMessageTone, String) {
    if done {
        (
            FormMessageTone::Neutral,
            translator.tr(snippet.copied_key()),
        )
    } else {
        (FormMessageTone::Error, translator.tr("connect-copy-failed"))
    }
}

#[cfg(test)]
mod tests;
