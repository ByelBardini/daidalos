//! Apoio das telas: o viewport como um retângulo na cor do fundo do mapa.

use daidalos_core::document::MAP_BACKGROUND_DEFAULT;
use dioxus::prelude::*;

#[component]
pub fn MapaEmBranco() -> Element {
    let background = MAP_BACKGROUND_DEFAULT.to_hex();
    rsx! {
        main { class: "editor-viewport",
            div { style: "position: absolute; inset: 48px; background: {background};" }
        }
    }
}
