//! O filtro SVG da tinta: um por tinta distinta, com os fatores do core numa
//! matriz diagonal, para o editor mostrar a cor da imagem exportada.

use daidalos_core::document::Tint;
use dioxus::prelude::*;

/// A definição de uma tinta no `<defs>`.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::editor::viewport) struct TintFilter {
    pub(in crate::editor::viewport) id: String,
    matrix: String,
}

impl TintFilter {
    pub(super) fn new(tint: Tint) -> Self {
        let [red, green, blue] = tint.factors();
        Self {
            id: filter_id(tint),
            matrix: format!("{red} 0 0 0 0 0 {green} 0 0 0 0 0 {blue} 0 0 0 0 0 1 0"),
        }
    }
}

/// A intensidade entra pelos bits: tintas diferentes nunca dividem um id.
pub(super) fn filter_id(tint: Tint) -> String {
    let color = tint.color;
    format!(
        "tint-{:02x}{:02x}{:02x}-{:08x}",
        color.red(),
        color.green(),
        color.blue(),
        tint.strength.get().to_bits()
    )
}

/// `sRGB` porque o padrão do SVG faz a conta em RGB linear, e a cor sairia
/// diferente da exportação.
#[component]
pub(in crate::editor::viewport) fn TintFilterDef(filter: TintFilter) -> Element {
    rsx! {
        filter { id: filter.id, "color-interpolation-filters": "sRGB",
            feColorMatrix { "type": "matrix", "values": filter.matrix }
        }
    }
}
