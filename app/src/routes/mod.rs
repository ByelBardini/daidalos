//! As telas do app e o roteamento entre elas: a biblioteca, os kits e o editor,
//! depois que a biblioteca local abre.

mod editor;
mod kits;
pub mod library;
mod library_boot;

#[cfg(test)]
mod routed_test_app;

pub use editor::{EditorRoute, EditorScreen, MapSaveLink, MinimapShown};
pub use kits::KitsRoute;
pub use library::LibraryRoute;
pub use library_boot::{LibraryBoot, LibraryPorts};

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

    use super::{EditorRoute, KitsRoute, LibraryRoute};

    /// As rotas do app: `/` é a biblioteca, `/kits` os kits de assets e
    /// `/maps/:id` o editor do mapa.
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
    /// ```
    #[derive(Debug, Clone, PartialEq, Routable)]
    #[rustfmt::skip]
    pub enum Route {
        /// A biblioteca de mapas, a primeira tela.
        #[route("/", LibraryRoute)]
        Library {},
        /// Os kits de assets importados.
        #[route("/kits", KitsRoute)]
        Kits {},
        /// O editor do mapa `id`.
        #[route("/maps/:id", EditorRoute)]
        Editor {
            /// O id do mapa aberto.
            id: String,
        },
    }
}
