//! A janela sem a moldura do Windows: minimizar, maximizar, fechar e arrastar
//! pelos controles do próprio app. O único lugar do app que fala com a janela
//! do `dioxus::desktop`.

use std::cell::Cell;
use std::rc::Rc;

use dioxus::desktop::tao::event::{Event, WindowEvent};
use dioxus::desktop::{WindowCloseBehaviour, window};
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

/// A janela no contexto: a porta, se ela está maximizada (o ícone do botão
/// troca entre maximizar e restaurar) e quem segura o fechamento. Sem ela no contexto (testes, mockup),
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
    close_hold: Rc<Cell<Option<Callback<(), bool>>>>,
}

impl WindowChromeHandle {
    /// A porta e o sinal de maximizada.
    #[must_use]
    pub fn new(chrome: Rc<dyn WindowChrome>, maximized: Signal<bool>) -> Self {
        Self {
            chrome,
            maximized,
            close_hold: Rc::default(),
        }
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

    /// Fecha, se ninguém segurar (ver [`WindowChromeHandle::hold_close`]).
    pub fn close(&self) {
        if !self.close_requested() {
            self.close_now();
        }
    }

    /// Fecha sem perguntar: o "Sair sem salvar".
    pub fn close_now(&self) {
        self.chrome.close();
    }

    /// Registra quem é perguntado antes de a janela fechar: a tela com algo
    /// por gravar grava ali mesmo e responde `true` só se a janela tem de
    /// ficar. Vale até [`WindowChromeHandle::release_close`].
    pub fn hold_close(&self, hold: Callback<(), bool>) {
        self.close_hold.set(Some(hold));
    }

    /// A tela saiu: ninguém mais segura o fechamento.
    pub fn release_close(&self) {
        self.close_hold.set(None);
    }

    /// Pergunta antes de fechar: `true` quando a janela tem de ficar aberta.
    #[must_use]
    pub fn close_requested(&self) -> bool {
        self.close_hold.get().is_some_and(|hold| hold.call(()))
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
        window().set_minimized(true);
    }

    fn toggle_maximize(&self) {
        window().toggle_maximized();
    }

    fn is_maximized(&self) -> bool {
        window().is_maximized()
    }

    fn close(&self) {
        let desktop = window();
        // Um pedido segurado antes pode ter deixado "fechar = esconder".
        desktop.set_close_behavior(WindowCloseBehaviour::WindowCloses);
        desktop.close();
    }

    fn start_drag(&self) {
        window().drag();
    }
}

/// Põe a janela real no contexto, segue o maximizar que vem de fora dos
/// botões (Win+↑, encaixe na borda, duplo clique: todo redimensionamento
/// relê o estado) e pergunta antes do fechamento que vem do sistema (Alt+F4,
/// barra de tarefas).
#[must_use = "o controle da janela também fica no contexto; descarte com let _ se só o contexto importa"]
pub fn use_desktop_window_chrome() -> WindowChromeHandle {
    let maximized = use_signal(|| DesktopWindowChrome.is_maximized());
    let handle =
        use_context_provider(|| WindowChromeHandle::new(Rc::new(DesktopWindowChrome), maximized));
    use_window_events(handle.clone(), maximized);
    handle
}

fn use_window_events(handle: WindowChromeHandle, maximized: Signal<bool>) {
    let mut hidden_by_hold = false;
    dioxus::desktop::use_wry_event_handler(move |event, _| {
        if std::mem::take(&mut hidden_by_hold) {
            show_again();
        }
        let Event::WindowEvent { event, .. } = event else {
            return;
        };
        match event {
            WindowEvent::Resized(_) => sync_maximized(maximized),
            WindowEvent::CloseRequested => hidden_by_hold = answer_system_close(&handle),
            _ => {}
        }
    });
}

/// O `dioxus-desktop` não deixa recusar o fechamento, só trocá-lo por
/// esconder a janela: quem segurou reaparece no evento seguinte.
fn answer_system_close(handle: &WindowChromeHandle) -> bool {
    let held = handle.close_requested();
    window().set_close_behavior(if held {
        WindowCloseBehaviour::WindowHides
    } else {
        WindowCloseBehaviour::WindowCloses
    });
    held
}

fn show_again() {
    let desktop = window();
    desktop.set_visible(true);
    desktop.set_minimized(false);
    desktop.set_focus();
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

    #[test]
    fn a_held_close_waits_until_it_is_released() {
        let mut dom = VirtualDom::new(|| rsx! {});
        dom.rebuild_in_place();
        dom.in_scope(ScopeId::ROOT, || {
            let chrome = Rc::new(RecordingChrome::default());
            let handle = WindowChromeHandle::new(chrome.clone(), Signal::new(false));
            handle.hold_close(Callback::new(|()| true));
            handle.close();
            assert!(chrome.calls.borrow().is_empty());
            handle.release_close();
            handle.close();
            assert_eq!(*chrome.calls.borrow(), ["close"]);
        });
    }

    #[test]
    fn closing_without_saving_does_not_ask_again() {
        let mut dom = VirtualDom::new(|| rsx! {});
        dom.rebuild_in_place();
        dom.in_scope(ScopeId::ROOT, || {
            let chrome = Rc::new(RecordingChrome::default());
            let handle = WindowChromeHandle::new(chrome.clone(), Signal::new(false));
            handle.hold_close(Callback::new(|()| true));
            handle.close_now();
            assert_eq!(*chrome.calls.borrow(), ["close"]);
        });
    }
}
