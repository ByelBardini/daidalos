use std::rc::Rc;
use std::time::Duration;

use dioxus::core::{ElementId, NoOpMutations};

use super::*;
use crate::i18n::Translator;
use crate::routes::library::fixtures::dom_events::{Listeners, mount, mouse, rerender, type_text};
use crate::services::{RecordingClipboard, TextClipboard};

const EXE: &str = r"C:\Users\mestre da mesa\AppData\Local\Daidalos\daidalos-app.exe";
const COPIED: &str = "Copiado. Agora cole onde o passo acima indica.";

#[component]
fn DialogUnderTest(exe_path: Option<String>) -> Element {
    rsx! { ConnectDialog { exe_path, on_close: |()| {} } }
}

fn dialog(exe_path: Option<&str>, clipboard: &Rc<RecordingClipboard>) -> VirtualDom {
    let props = DialogUnderTestProps {
        exe_path: exe_path.map(str::to_owned),
    };
    let dom = VirtualDom::new_with_props(DialogUnderTest, props);
    dom.provide_root_context(translator());
    let port: Rc<dyn TextClipboard> = Rc::<RecordingClipboard>::clone(clipboard);
    dom.provide_root_context(port);
    dom
}

fn translator() -> Translator {
    Translator::pt_br().expect("the embedded pt-BR files load")
}

fn snippet(client: AiClient) -> String {
    client.snippet(EXE, &translator())
}

/// O texto como o `dioxus-ssr` escreve dentro do `<pre>`.
fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('"', "&#34;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

async fn settle(dom: &mut VirtualDom) -> String {
    for _ in 0..3 {
        let _ = tokio::time::timeout(Duration::from_millis(20), dom.wait_for_work()).await;
        dom.render_immediate(&mut NoOpMutations);
    }
    dioxus_ssr::render(dom)
}

/// Escolhe a IA no seletor e devolve os ouvintes do novo render.
fn pick(dom: &mut VirtualDom, listeners: Listeners, client: AiClient) -> Listeners {
    let select = listeners.of("input");
    assert_eq!(select.len(), 1, "one picker");
    type_text(dom, select[0], client.value());
    rerender(dom).and(listeners)
}

/// Clica todos os botões: o "Fechar" do teste não faz nada, então só o
/// "Copiar" deixa rastro.
fn click_every_button(dom: &VirtualDom, listeners: &Listeners) {
    let mut buttons: Vec<ElementId> = listeners.of("click");
    buttons.sort_by_key(|id| id.0);
    buttons.dedup();
    for button in buttons {
        mouse(dom, "click", button);
    }
}

#[test]
fn the_dialog_opens_on_claude_code_with_every_ai_in_the_picker() {
    let mut dom = dialog(Some(EXE), &Rc::default());
    dom.rebuild_in_place();
    let html = dioxus_ssr::render(&dom);
    for text in [
        "Conectar uma IA",
        "Qual IA você usa?",
        "Claude Code",
        "Claude Desktop",
        "ChatGPT e Codex",
        "Gemini CLI",
        "Cursor",
        "VS Code",
        "Outra",
        "Cole no terminal e rode uma vez.",
        "Copiar",
        "Fechar",
    ] {
        assert!(html.contains(text), "{text}: {html}");
    }
    assert!(
        html.contains(&escaped(&snippet(AiClient::ClaudeCode))),
        "{html}"
    );
    assert!(
        html.contains("value=\"claude-code\" selected=true"),
        "{html}"
    );
    assert!(!html.contains("form-message"), "{html}");
}

#[test]
fn picking_another_ai_swaps_the_step_and_the_snippet() {
    let mut dom = dialog(Some(EXE), &Rc::default());
    let listeners = mount(&mut dom);
    pick(&mut dom, listeners, AiClient::VsCode);
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("MCP: Open User Configuration"), "{html}");
    assert!(
        html.contains(&escaped(&snippet(AiClient::VsCode))),
        "{html}"
    );
    assert!(!html.contains("claude mcp add"), "{html}");
    assert!(!html.contains("Cole no terminal"), "{html}");
}

#[test]
fn the_other_ai_shows_the_program_and_the_argument() {
    let mut dom = dialog(Some(EXE), &Rc::default());
    let listeners = mount(&mut dom);
    pick(&mut dom, listeners, AiClient::Other);
    let html = dioxus_ssr::render(&dom);
    assert!(
        html.contains(&format!("Programa: {}", escaped(EXE))),
        "{html}"
    );
    assert!(html.contains("Argumento: --mcp"), "{html}");
}

#[tokio::test]
async fn copy_writes_the_snippet_of_the_chosen_ai() {
    for client in [
        AiClient::ClaudeCode,
        AiClient::ChatGptCodex,
        AiClient::Other,
    ] {
        let clipboard = Rc::new(RecordingClipboard::default());
        let mut dom = dialog(Some(EXE), &clipboard);
        let listeners = mount(&mut dom);
        let listeners = pick(&mut dom, listeners, client);
        click_every_button(&dom, &listeners);
        let html = settle(&mut dom).await;
        assert_eq!(clipboard.written(), [snippet(client)], "{client:?}");
        assert!(html.contains(COPIED), "{html}");
        assert!(html.contains("role=\"status\""), "{html}");
    }
}

#[tokio::test]
async fn the_copied_notice_goes_away_when_the_ai_changes() {
    let clipboard = Rc::new(RecordingClipboard::default());
    let mut dom = dialog(Some(EXE), &clipboard);
    let listeners = mount(&mut dom);
    click_every_button(&dom, &listeners);
    let _ = tokio::time::timeout(Duration::from_millis(20), dom.wait_for_work()).await;
    let listeners = rerender(&mut dom).and(listeners);
    assert!(dioxus_ssr::render(&dom).contains(COPIED));
    pick(&mut dom, listeners, AiClient::Cursor);
    let html = dioxus_ssr::render(&dom);
    assert!(!html.contains(COPIED), "{html}");
    assert!(!html.contains("form-message"), "{html}");
}

#[tokio::test]
async fn a_refused_copy_asks_for_ctrl_c() {
    let clipboard = Rc::new(RecordingClipboard::refusing());
    let mut dom = dialog(Some(EXE), &clipboard);
    let listeners = mount(&mut dom);
    click_every_button(&dom, &listeners);
    let html = settle(&mut dom).await;
    assert_eq!(clipboard.written(), [snippet(AiClient::ClaudeCode)]);
    assert!(html.contains("role=\"alert\""), "{html}");
    assert!(html.contains("use Ctrl+C"), "{html}");
    assert!(!html.contains(COPIED), "{html}");
}

#[test]
fn without_the_program_path_there_is_no_picker_and_nothing_to_copy() {
    let mut dom = dialog(None, &Rc::default());
    dom.rebuild_in_place();
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("Não achei o programa"), "{html}");
    assert!(!html.contains("<select"), "{html}");
    assert!(!html.contains("Copiar"), "{html}");
    assert!(html.contains("Fechar"), "{html}");
}
