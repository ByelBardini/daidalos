//! A rota `/kits`: liga a [`KitsScreen`] à navegação e ao painel da biblioteca.
//! O catálogo, a importação e a remoção vêm do contexto do `KitHost`.

mod kit_rows;
mod kits_screen;

use dioxus::prelude::*;

use self::kits_screen::KitsScreen;
use super::library::{KitsSidePanel, use_back_to_library};
use crate::state::LibraryPlace;

/// Os kits importados, com "Importar kit…" e "Remover".
///
/// # Examples
///
/// ```
/// use daidalos_app::routes::Route;
///
/// assert_eq!(Route::Kits {}.to_string(), "/kits");
/// ```
#[component]
pub fn KitsRoute() -> Element {
    let back = use_back_to_library();
    rsx! {
        KitsScreen {
            side: rsx! { KitsSidePanel {} },
            on_library: move |()| back.call(LibraryPlace::Folder(None)),
        }
    }
}

#[cfg(test)]
mod tests;
