//! As telas do app e o roteamento entre elas: a biblioteca e o editor ficam
//! sob a guarda da sessão; o login, fora dela.

pub mod boot;
mod editor;
pub mod library;
pub mod login;
mod session_gate;

#[cfg(test)]
mod routed_test_app;

pub use editor::{EditorRoute, EditorScreen, MapSaveLink};
pub use library::LibraryRoute;
pub use session_gate::{LoginRoute, SessionGate, SessionPorts, use_session_root};

pub use route::Route;

// O derive `Routable` do dioxus-router 0.7.10 gera impls que o rustc 1.100
// acusa como código inalcançável. O `allow` no enum não chega a elas: no
// módulo, chega, e fica restrito ao enum.
#[allow(
    unreachable_code,
    reason = "o derive `Routable` do dioxus-router 0.7.10 gera código que o rustc 1.100 acusa como inalcançável"
)]
mod route {
    use dioxus::prelude::*;

    use super::{EditorRoute, LibraryRoute, LoginRoute, SessionGate};

    /// As rotas do app. Sem sessão conferida, qualquer rota sob a [`SessionGate`]
    /// cai no login; com ela, `/` é a biblioteca e `/maps/:id` o editor do mapa.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::routes::Route;
    ///
    /// assert_eq!(Route::Library {}.to_string(), "/");
    /// assert_eq!(
    ///     "/maps/m1".parse::<Route>().ok(),
    ///     Some(Route::Editor { id: "m1".to_owned() })
    /// );
    /// assert_eq!("/login".parse::<Route>().ok(), Some(Route::Login {}));
    /// ```
    #[derive(Debug, Clone, PartialEq, Routable)]
    #[rustfmt::skip]
    pub enum Route {
        #[layout(SessionGate)]
            /// A biblioteca de mapas, a tela logo depois do login.
            #[route("/", LibraryRoute)]
            Library {},
            /// O editor do mapa `id`.
            #[route("/maps/:id", EditorRoute)]
            Editor {
                /// O id do mapa aberto.
                id: String,
            },
        #[end_layout]
        /// O formulário de entrada.
        #[route("/login", LoginRoute)]
        Login {},
    }
}
