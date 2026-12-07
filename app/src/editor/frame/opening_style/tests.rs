use super::*;
use crate::i18n::Translator;

#[component]
fn Bar(kind: OpeningKind) -> Element {
    rsx! { OpeningStyleBar { title: "Próxima abertura", kind, on_change: |_| {} } }
}

fn render(kind: OpeningKind) -> String {
    let mut dom = VirtualDom::new_with_props(Bar, BarProps { kind });
    dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

#[test]
fn bar_marks_the_chosen_kind_only() {
    let html = render(OpeningKind::Window);
    assert!(html.contains("Próxima abertura"), "{html}");
    assert!(
        html.contains("aria-checked=\"true\" aria-label=\"Janela\""),
        "{html}"
    );
    assert!(
        html.contains("aria-checked=\"false\" aria-label=\"Porta\""),
        "{html}"
    );
}
