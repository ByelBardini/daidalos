//! Barra de título da moldura: a marca, o caminho até o mapa, desfazer/refazer
//! e, com sessão, a conta com o botão Sair.

use dioxus::prelude::*;

use crate::components::{
    IconButton, IconName, WindowControls, WindowDragRegion, use_window_control_labels,
};
use crate::i18n::{MessageArg, use_translator};

const BRAND_ICON: Asset = asset!("/assets/brand/daidalos-icon.svg");

/// A conta mostrada na barra de título: o nome e o que o "Sair" faz.
#[derive(Clone, PartialEq)]
pub struct TitleBarAccount {
    /// O nome de usuário da sessão.
    pub username: String,
    /// Chamado no clique do "Sair".
    pub on_sign_out: EventHandler<()>,
}

/// Barra de título sem documento: "Biblioteca / Mapa sem nome", desfazer e
/// refazer desabilitados (a pilha de comandos chega com o documento do mapa).
/// Com `account`, o nome do usuário e o "Sair" vêm depois de desfazer/refazer;
/// sem ela (o mockup e a cena de carga), a barra não mostra conta.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::TitleBar;
/// use daidalos_app::i18n::Translator;
/// use dioxus::prelude::*;
///
/// fn title() -> Element {
///     rsx! { TitleBar {} }
/// }
/// # let mut dom = VirtualDom::new(title);
/// # dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("Mapa sem nome"));
/// ```
#[component]
pub fn TitleBar(#[props(default)] account: Option<TitleBarAccount>) -> Element {
    let translator = use_translator();
    let window_labels = use_window_control_labels();
    rsx! {
        header { class: "title-bar",
            img {
                class: "title-bar__brand",
                src: BRAND_ICON,
                alt: translator.tr("app-name"),
            }
            p { class: "title-bar__path",
                span { class: "title-bar__library", {translator.tr("editor-breadcrumb-library")} }
                span { class: "title-bar__map", {translator.tr("editor-untitled-map")} }
            }
            WindowDragRegion {}
            div { class: "title-bar__actions",
                IconButton {
                    icon: IconName::Undo,
                    aria_label: translator.tr("editor-undo"),
                    disabled: true,
                }
                IconButton {
                    icon: IconName::Redo,
                    aria_label: translator.tr("editor-redo"),
                    disabled: true,
                }
            }
            if let Some(account) = account {
                AccountBadge { account }
            }
            WindowControls { labels: window_labels }
        }
    }
}

/// O nome da conta e o botão de ícone "Sair da conta <usuário>".
#[component]
fn AccountBadge(account: TitleBarAccount) -> Element {
    let translator = use_translator();
    let label = translator.tr_with(
        "editor-sign-out",
        &[("username", MessageArg::from(account.username.as_str()))],
    );
    let on_sign_out = account.on_sign_out;
    rsx! {
        div { class: "title-bar__account",
            span { class: "title-bar__user", {account.username} }
            IconButton {
                icon: IconName::LogOut,
                aria_label: label,
                onclick: move |_| on_sign_out.call(()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use dioxus::core::{ElementId, Mutation};
    use dioxus::html::{
        PlatformEventData, SerializedHtmlEventConverter, SerializedMouseData, set_event_converter,
    };

    use super::*;
    use crate::i18n::Translator;

    fn render_title() -> String {
        let mut dom = VirtualDom::new(|| rsx! { TitleBar {} });
        dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn shows_the_untitled_map_inside_the_library() {
        let html = render_title();
        assert!(
            html.contains("<span class=\"title-bar__library\">Biblioteca</span>"),
            "{html}"
        );
        assert!(
            html.contains("<span class=\"title-bar__map\">Mapa sem nome</span>"),
            "{html}"
        );
    }

    #[test]
    fn undo_and_redo_are_disabled() {
        let html = render_title();
        for label in ["Desfazer (Ctrl+Z)", "Refazer (Ctrl+Y)"] {
            let button = html
                .split("<button")
                .find(|piece| piece.contains(label))
                .expect("the title bar renders both history buttons");
            assert!(button.contains(" disabled"), "{label} enabled: {html}");
        }
    }

    #[test]
    fn brand_icon_is_named_for_screen_readers() {
        let html = render_title();
        assert!(html.contains("alt=\"Daidalos\""), "{html}");
    }

    #[test]
    fn without_an_account_there_is_no_user_nor_sign_out() {
        let html = render_title();
        assert!(!html.contains("title-bar__account"), "{html}");
        assert!(!html.contains("Sair da conta"), "{html}");
    }

    /// Quantas vezes o "Sair" foi chamado; o handler registrado na conta.
    #[derive(Clone, Default)]
    struct SignOutRecorder {
        calls: Rc<Cell<u32>>,
    }

    #[component]
    fn SignedInTitle(username: String, recorder: SignOutRecorder) -> Element {
        let calls = recorder.calls;
        let account = TitleBarAccount {
            username,
            on_sign_out: EventHandler::new(move |()| calls.set(calls.get() + 1)),
        };
        rsx! { TitleBar { account } }
    }

    impl PartialEq for SignOutRecorder {
        fn eq(&self, other: &Self) -> bool {
            Rc::ptr_eq(&self.calls, &other.calls)
        }
    }

    fn signed_in_dom(recorder: &SignOutRecorder) -> VirtualDom {
        let props = SignedInTitleProps {
            username: "mestre".to_owned(),
            recorder: recorder.clone(),
        };
        let dom = VirtualDom::new_with_props(SignedInTitle, props);
        dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
        dom
    }

    #[test]
    fn with_an_account_shows_the_user_and_sign_out_after_the_history() {
        let mut dom = signed_in_dom(&SignOutRecorder::default());
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        let user = html
            .find("<span class=\"title-bar__user\">mestre</span>")
            .expect("the user name is shown");
        let sign_out = html
            .find("aria-label=\"Sair da conta mestre\"")
            .expect("the sign out button names the account");
        let redo = html.find("Refazer (Ctrl+Y)").expect("redo");
        assert!(redo < user && user < sign_out, "{html}");
        assert!(html.contains("class=\"title-bar__account\""), "{html}");
    }

    struct StillWindow;

    impl crate::services::WindowChrome for StillWindow {
        fn minimize(&self) {}
        fn toggle_maximize(&self) {}
        fn is_maximized(&self) -> bool {
            false
        }
        fn close(&self) {}
        fn start_drag(&self) {}
    }

    #[component]
    fn TitleInWindow() -> Element {
        use_context_provider(|| {
            crate::services::WindowChromeHandle::new(Rc::new(StillWindow), Signal::new(false))
        });
        let account = TitleBarAccount {
            username: "mestre".to_owned(),
            on_sign_out: EventHandler::new(|()| {}),
        };
        rsx! { TitleBar { account } }
    }

    #[test]
    fn in_the_frameless_window_the_controls_close_the_bar_after_sign_out() {
        let mut dom = VirtualDom::new(TitleInWindow);
        dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        let sign_out = html.find("Sair da conta mestre").expect("sign out");
        let close = html.find("aria-label=\"Fechar\"").expect("close");
        let drag = html.find("class=\"window-drag\"").expect("drag region");
        let undo = html.find("Desfazer (Ctrl+Z)").expect("undo");
        assert!(drag < undo && sign_out < close, "{html}");
        assert!(html.contains("aria-label=\"Minimizar\""), "{html}");
    }

    #[test]
    fn clicking_sign_out_calls_the_account_handler_once() {
        let recorder = SignOutRecorder::default();
        let mut dom = signed_in_dom(&recorder);
        let edits = dom.rebuild_to_vec().edits;
        let clickable: Vec<ElementId> = edits
            .iter()
            .filter_map(|edit| match edit {
                Mutation::NewEventListener { name, id } if name == "click" => Some(*id),
                _ => None,
            })
            .collect();
        assert_eq!(clickable.len(), 3, "undo, redo and sign out: {edits:?}");
        set_event_converter(Box::new(SerializedHtmlEventConverter));
        // Clica em todos: só o Sair tem o handler da conta.
        for button in clickable {
            let click = PlatformEventData::new(Box::new(SerializedMouseData::default()));
            dom.runtime()
                .handle_event("click", Event::new(Rc::new(click), true), button);
        }
        assert_eq!(recorder.calls.get(), 1);
    }
}
