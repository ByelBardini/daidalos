//! As telas do app e o roteamento entre elas: o editor fica sob a guarda da
//! sessão; o login, fora dela.

pub mod boot;
mod editor;
pub mod login;
mod session_gate;

use dioxus::prelude::*;

pub use editor::EditorScreen;
pub use session_gate::{LoginRoute, SessionGate, SessionPorts, use_session_root};

/// As rotas do app. Sem sessão conferida, qualquer rota sob a [`SessionGate`]
/// cai no login; telas futuras (biblioteca, configurações) entram aqui.
///
/// # Examples
///
/// ```
/// use daidalos_app::routes::Route;
///
/// assert_eq!(Route::Editor {}.to_string(), "/");
/// assert_eq!("/login".parse::<Route>().ok(), Some(Route::Login {}));
/// ```
#[derive(Debug, Clone, PartialEq, Routable)]
#[rustfmt::skip]
pub enum Route {
    #[layout(SessionGate)]
        /// A moldura do editor.
        #[route("/", EditorScreen)]
        Editor {},
    #[end_layout]
    /// O formulário de entrada.
    #[route("/login", LoginRoute)]
    Login {},
}
