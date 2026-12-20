use std::rc::Rc;
use std::time::Duration;

use dioxus::core::NoOpMutations;

use super::*;
use crate::i18n::Translator;
use crate::routes::library::fixtures::dom_events::{mount, mouse};
use crate::services::{RecordingClipboard, TextClipboard};

const EXE: &str = r"C:\Users\mestre da mesa\AppData\Local\Daidalos\daidalos-app.exe";

#[component]
fn DialogUnderTest(exe_path: Option<String>) -> Element {
    rsx! { ConnectDialog { exe_path, on_close: |()| {} } }
}

fn dialog(exe_path: Option<&str>, clipboard: &Rc<RecordingClipboard>) -> VirtualDom {
    let props = DialogUnderTestProps {
        exe_path: exe_path.map(str::to_owned),
    };
    let dom = VirtualDom::new_with_props(DialogUnderTest, props);
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    let port: Rc<dyn TextClipboard> = Rc::<RecordingClipboard>::clone(clipboard);
    dom.provide_root_context(port);
    dom
}

async fn settle(dom: &mut VirtualDom) -> String {
    for _ in 0..3 {
        let _ = tokio::time::timeout(Duration::from_millis(20), dom.wait_for_work()).await;
        dom.render_immediate(&mut NoOpMutations);
    }
    dioxus_ssr::render(dom)
}

/// Clica o botão de número `index` e devolve o que foi copiado e o HTML.
async fn click_button(index: usize, clipboard: RecordingClipboard) -> (Vec<String>, String) {
    let clipboard = Rc::new(clipboard);
    let mut dom = dialog(Some(EXE), &clipboard);
    let buttons = mount(&mut dom).of("click");
    assert_eq!(buttons.len(), 3, "two copy buttons and close");
    mouse(&dom, "click", buttons[index]);
    let html = settle(&mut dom).await;
    (clipboard.written(), html)
}

#[test]
fn the_command_quotes_the_program_path() {
    assert_eq!(
        claude_code_command(EXE),
        format!("claude mcp add --scope user daidalos -- \"{EXE}\" --mcp")
    );
}

#[test]
fn the_desktop_config_is_valid_json_with_the_path_escaped() {
    let config = claude_desktop_config(EXE);
    let parsed: serde_json::Value = serde_json::from_str(&config).expect("valid JSON");
    let server = &parsed["mcpServers"]["daidalos"];
    assert_eq!(server["command"], EXE);
    assert_eq!(server["args"], serde_json::json!(["--mcp"]));
}

#[test]
fn the_dialog_shows_both_snippets_and_no_message_before_copying() {
    let mut dom = dialog(Some(EXE), &Rc::default());
    dom.rebuild_in_place();
    let html = dioxus_ssr::render(&dom);
    for text in [
        "Conectar ao Claude",
        "Claude Code",
        "Claude Desktop",
        "claude mcp add --scope user daidalos",
        "mcpServers",
        "Copiar comando",
        "Copiar configuração",
        "Fechar",
    ] {
        assert!(html.contains(text), "{text}: {html}");
    }
    assert!(!html.contains("form-message"), "{html}");
}

#[tokio::test]
async fn each_copy_button_writes_its_own_snippet() {
    let mut copied = Vec::new();
    for index in 0..3 {
        copied.extend(click_button(index, RecordingClipboard::default()).await.0);
    }
    copied.sort();
    let mut expected = [claude_code_command(EXE), claude_desktop_config(EXE)];
    expected.sort();
    assert_eq!(copied, expected);
}

#[tokio::test]
async fn a_copy_says_what_was_copied() {
    for index in 0..3 {
        let (copied, html) = click_button(index, RecordingClipboard::default()).await;
        let Some(text) = copied.first() else { continue };
        let expected = if text.starts_with("claude ") {
            "Comando copiado. Cole no terminal."
        } else {
            "Configuração copiada. Cole no arquivo de configuração."
        };
        assert!(html.contains(expected), "{html}");
        assert!(html.contains("role=\"status\""), "{html}");
    }
}

#[tokio::test]
async fn a_refused_copy_asks_for_ctrl_c() {
    let mut failures = 0;
    for index in 0..3 {
        let (copied, html) = click_button(index, RecordingClipboard::refusing()).await;
        if copied.is_empty() {
            continue;
        }
        failures += 1;
        assert!(html.contains("role=\"alert\""), "{html}");
        assert!(html.contains("use Ctrl+C"), "{html}");
        assert!(!html.contains("copiado."), "{html}");
    }
    assert_eq!(failures, 2);
}

#[test]
fn without_the_program_path_there_is_nothing_to_copy() {
    let mut dom = dialog(None, &Rc::default());
    dom.rebuild_in_place();
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("Não achei o programa"), "{html}");
    assert!(!html.contains("Copiar"), "{html}");
    assert!(html.contains("Fechar"), "{html}");
}
