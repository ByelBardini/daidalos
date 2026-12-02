//! A janela sem a moldura do Windows: minimizar, maximizar, fechar e arrastar
//! pelos controles do próprio app. O único lugar do app que fala com a janela
//! do `dioxus::desktop`.

use std::rc::Rc;

use dioxus::prelude::*;

/// O que os controles da janela pedem ao sistema.
pub trait WindowChrome {
    /// Minimiza a janela.
    fn minimize(&self);
    /// Maximiza, ou restaura se já está maximizada.
    fn toggle_maximize(&self);
    /// Se a janela está maximizada agora.
    fn is_maximized(&self) -> bool;
    /// Fecha a janela (e o app).
    fn close(&self);
    /// Começa a arrastar a janela com o botão esquerdo segurado.
    fn start_drag(&self);
}

/// A janela no contexto: a porta e se ela está maximizada (o ícone do botão
/// troca entre maximizar e restaurar). Sem ela no contexto (testes, mockup),
/// as telas não desenham controles de janela.
///
/// # Examples
///
/// ```
/// use std::rc::Rc;
/// use daidalos_app::services::{WindowChrome, WindowChromeHandle};
/// use dioxus::prelude::*;
///
/// struct Still;
/// impl WindowChrome for Still {
///     fn minimize(&self) {}
///     fn toggle_maximize(&self) {}
///     fn is_maximized(&self) -> bool { false }
///     fn close(&self) {}
///     fn start_drag(&self) {}
/// }
///
/// fn app() -> Element {
///     let handle = WindowChromeHandle::new(Rc::new(Still), Signal::new(false));
///     rsx! { "{handle.is_maximized()}" }
/// }
/// # let mut dom = VirtualDom::new(app);
/// # dom.rebuild_in_place();
/// # assert_eq!(dioxus_ssr::render(&dom), "false");
/// ```
#[derive(Clone)]
pub struct WindowChromeHandle {
    chrome: Rc<dyn WindowChrome>,
    maximized: Signal<bool>,
}

impl WindowChromeHandle {
    /// A porta e o sinal de maximizada.
    #[must_use]
    pub fn new(chrome: Rc<dyn WindowChrome>, maximized: Signal<bool>) -> Self {
        Self { chrome, maximized }
    }

    /// Se a janela está maximizada (reativo: quem lê redesenha quando muda).
    #[must_use]
    pub fn is_maximized(&self) -> bool {
        (self.maximized)()
    }

    /// Minimiza.
    pub fn minimize(&self) {
        self.chrome.minimize();
    }

    /// Maximiza ou restaura e atualiza o sinal.
    pub fn toggle_maximize(&self) {
        self.chrome.toggle_maximize();
        let mut maximized = self.maximized;
        maximized.set(self.chrome.is_maximized());
    }

    /// Fecha.
    pub fn close(&self) {
        self.chrome.close();
    }

    /// Começa a arrastar.
    pub fn start_drag(&self) {
        self.chrome.start_drag();
    }
}

impl PartialEq for WindowChromeHandle {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.chrome, &other.chrome) && self.maximized == other.maximized
    }
}

/// A janela de verdade do `dioxus::desktop`, pedida a cada chamada.
#[derive(Debug, Clone, Copy, Default)]
pub struct DesktopWindowChrome;

impl WindowChrome for DesktopWindowChrome {
    fn minimize(&self) {
        dioxus::desktop::window().set_minimized(true);
    }

    fn toggle_maximize(&self) {
        dioxus::desktop::window().toggle_maximized();
    }

    fn is_maximized(&self) -> bool {
        dioxus::desktop::window().is_maximized()
    }

    fn close(&self) {
        dioxus::desktop::window().close();
    }

    fn start_drag(&self) {
        dioxus::desktop::window().drag();
    }
}

/// Põe a janela real no contexto e segue o maximizar que vem de fora dos
/// botões (Win+↑, encaixe na borda, duplo clique): todo redimensionamento
/// relê o estado.
#[must_use = "o controle da janela também fica no contexto; descarte com let _ se só o contexto importa"]
pub fn use_desktop_window_chrome() -> WindowChromeHandle {
    let maximized = use_signal(|| DesktopWindowChrome.is_maximized());
    dioxus::desktop::use_wry_event_handler(move |event, _| {
        if let dioxus::desktop::tao::event::Event::WindowEvent {
            event: dioxus::desktop::tao::event::WindowEvent::Resized(_),
            ..
        } = event
        {
            sync_maximized(maximized);
        }
    });
    use_context_provider(|| WindowChromeHandle::new(Rc::new(DesktopWindowChrome), maximized))
}

fn sync_maximized(mut maximized: Signal<bool>) {
    let now = DesktopWindowChrome.is_maximized();
    if maximized() != now {
        maximized.set(now);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use super::*;

    #[derive(Default)]
    struct RecordingChrome {
        calls: RefCell<Vec<&'static str>>,
        maximized: Cell<bool>,
    }

    impl WindowChrome for RecordingChrome {
        fn minimize(&self) {
            self.calls.borrow_mut().push("minimize");
        }
        fn toggle_maximize(&self) {
            self.calls.borrow_mut().push("toggle_maximize");
            self.maximized.set(!self.maximized.get());
        }
        fn is_maximized(&self) -> bool {
            self.maximized.get()
        }
        fn close(&self) {
            self.calls.borrow_mut().push("close");
        }
        fn start_drag(&self) {
            self.calls.borrow_mut().push("start_drag");
        }
    }

    #[test]
    fn toggling_updates_the_maximized_signal() {
        let mut dom = VirtualDom::new(|| rsx! {});
        dom.rebuild_in_place();
        dom.in_scope(ScopeId::ROOT, || {
            let chrome = Rc::new(RecordingChrome::default());
            let handle = WindowChromeHandle::new(chrome.clone(), Signal::new(false));
            handle.toggle_maximize();
            assert!(handle.is_maximized());
            handle.toggle_maximize();
            assert!(!handle.is_maximized());
            assert_eq!(
                *chrome.calls.borrow(),
                ["toggle_maximize", "toggle_maximize"]
            );
        });
    }

    #[test]
    fn each_action_reaches_the_window_once() {
        let mut dom = VirtualDom::new(|| rsx! {});
        dom.rebuild_in_place();
        dom.in_scope(ScopeId::ROOT, || {
            let chrome = Rc::new(RecordingChrome::default());
            let handle = WindowChromeHandle::new(chrome.clone(), Signal::new(false));
            handle.minimize();
            handle.start_drag();
            handle.close();
            assert_eq!(*chrome.calls.borrow(), ["minimize", "start_drag", "close"]);
        });
    }
}
