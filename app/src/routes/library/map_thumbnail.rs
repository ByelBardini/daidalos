//! A miniatura do mapa na grade: o fundo e o grid do `preview` da listagem,
//! em SVG 4:3. A cor, a opacidade e o pontilhado são os do documento, com a
//! mesma conta do viewport do editor.

use daidalos_api::library::MapId;
use daidalos_api::maps::MapPreview;
use daidalos_core::document::GridSettings;
use dioxus::prelude::*;

use crate::editor::viewport::grid_dash_array;

/// Lado da célula da miniatura, nas unidades do `viewBox` 160 × 120.
const THUMBNAIL_CELL: f32 = 16.0;
/// Espessura mínima da linha: abaixo disso o grid some na miniatura.
const MIN_THUMBNAIL_STROKE: f32 = 1.0;

/// Espessura da linha do grid na miniatura: a do documento numa célula de 16
/// unidades, nunca menos de 1.
///
/// # Examples
///
/// ```
/// use daidalos_app::routes::library::thumbnail_stroke_width;
/// use daidalos_core::document::GridSettings;
///
/// assert!((thumbnail_stroke_width(GridSettings::default()) - 1.0).abs() < f32::EPSILON);
/// ```
#[must_use]
pub fn thumbnail_stroke_width(grid: GridSettings) -> f32 {
    (grid.thickness.get() * THUMBNAIL_CELL).max(MIN_THUMBNAIL_STROKE)
}

/// O id do `pattern` do grid, tirado do id do mapa: sem colisão na página.
fn pattern_id(map: &MapId) -> String {
    let safe: String = map
        .as_str()
        .chars()
        .map(|symbol| {
            if symbol.is_ascii_alphanumeric() {
                symbol
            } else {
                '-'
            }
        })
        .collect();
    format!("map-grid-{safe}")
}

/// A miniatura (`.map-tile__thumb`, `aria-hidden`). Com `image` (um `data:`
/// URI), um `img` com o desenho inteiro sobre a cor de fundo do mapa; sem ela,
/// um `svg` com o `rect` do fundo e um `pattern` de grid (grid invisível → só o
/// fundo). `fill_box` faz a imagem caber numa caixa de tamanho fixo (a linha
/// da lixeira).
///
/// # Examples
///
/// ```
/// use daidalos_api::library::MapId;
/// use daidalos_api::maps::MapPreview;
/// use daidalos_app::routes::library::MapThumbnail;
/// use daidalos_core::document::{DocumentName, MapDocument};
/// use dioxus::prelude::*;
///
/// fn thumb() -> Element {
///     let map = MapDocument::new(DocumentName::new("Taverna").expect("valid name"));
///     rsx! { MapThumbnail { preview: MapPreview::of(&map), id: MapId::new("m1") } }
/// }
/// # let mut dom = VirtualDom::new(thumb);
/// # dom.rebuild_in_place();
/// # assert!(dioxus_ssr::render(&dom).contains("map-grid-m1"));
/// ```
#[component]
pub fn MapThumbnail(
    preview: MapPreview,
    id: MapId,
    #[props(default)] image: Option<String>,
    #[props(default)] fill_box: bool,
) -> Element {
    if let Some(image) = image {
        return picture(image, preview, fill_box);
    }
    let grid = preview.grid;
    let pattern = pattern_id(&id);
    let stroke_width = thumbnail_stroke_width(grid);
    rsx! {
        svg {
            class: "map-tile__thumb thumb",
            "viewBox": "0 0 160 120",
            "preserveAspectRatio": "xMidYMid slice",
            "aria-hidden": "true",
            if grid.visible {
                defs {
                    pattern {
                        id: "{pattern}",
                        width: "16",
                        height: "16",
                        "patternUnits": "userSpaceOnUse",
                        path {
                            d: "M16 0H0V16",
                            fill: "none",
                            stroke: grid.color.to_hex(),
                            stroke_opacity: "{grid.opacity.get()}",
                            stroke_width: "{stroke_width}",
                            stroke_dasharray: grid_dash_array(grid.style, stroke_width),
                        }
                    }
                }
            }
            rect { width: "160", height: "120", fill: preview.background.to_hex() }
            if grid.visible {
                rect { width: "160", height: "120", fill: "url(#{pattern})" }
            }
        }
    }
}

/// Na caixa de tamanho fixo a imagem ocupa tudo, e a moldura é a da caixa.
const FILL_BOX_STYLE: &str = " width: 100%; height: 100%; aspect-ratio: auto; border: none;";

/// O desenho do mapa, inteiro (`contain`), com o fundo dele nas sobras.
fn picture(image: String, preview: MapPreview, fill_box: bool) -> Element {
    let background = preview.background.to_hex();
    let fill = if fill_box { FILL_BOX_STYLE } else { "" };
    rsx! {
        img {
            class: "map-tile__thumb thumb",
            src: image,
            alt: "",
            "aria-hidden": "true",
            style: "object-fit: contain; background-color: {background};{fill}",
        }
    }
}

#[cfg(test)]
mod tests {
    use daidalos_core::document::{Color, GridLineStyle, Opacity};

    use super::*;

    fn stone_preview(style: GridLineStyle) -> MapPreview {
        MapPreview {
            background: Color::from_hex("#4a5560").expect("valid hex"),
            grid: GridSettings {
                color: Color::from_hex("#eae5da").expect("valid hex"),
                opacity: Opacity::new(0.18).expect("valid opacity"),
                style,
                ..GridSettings::default()
            },
        }
    }

    fn render(preview: MapPreview, id: &str) -> String {
        let props = MapThumbnailProps {
            preview,
            id: MapId::new(id),
            image: None,
            fill_box: false,
        };
        let mut dom = VirtualDom::new_with_props(MapThumbnail, props);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn draws_the_background_and_the_dotted_grid_of_the_preview() {
        let html = render(stone_preview(GridLineStyle::Dotted), "m1");
        assert!(html.contains("fill=\"#4a5560\""), "{html}");
        assert!(html.contains("stroke=\"#eae5da\""), "{html}");
        assert!(html.contains("stroke-opacity=\"0.18\""), "{html}");
        assert!(html.contains("stroke-dasharray=\"1 2\""), "{html}");
        assert!(html.contains("aria-hidden=\"true\""), "{html}");
    }

    #[test]
    fn a_line_grid_has_no_dash_array() {
        let html = render(stone_preview(GridLineStyle::Line), "m1");
        assert!(!html.contains("stroke-dasharray"), "{html}");
    }

    #[test]
    fn the_pattern_id_comes_from_the_map_id() {
        let html = render(stone_preview(GridLineStyle::Line), "0193-ab/c");
        assert!(html.contains("id=\"map-grid-0193-ab-c\""), "{html}");
        assert!(html.contains("fill=\"url(#map-grid-0193-ab-c)\""), "{html}");
    }

    #[test]
    fn a_picture_replaces_the_grid_and_is_shown_whole_over_the_background() {
        let props = MapThumbnailProps {
            preview: stone_preview(GridLineStyle::Line),
            id: MapId::new("m1"),
            image: Some("data:image/png;base64,cG5n".to_owned()),
            fill_box: false,
        };
        let mut dom = VirtualDom::new_with_props(MapThumbnail, props);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.starts_with("<img"), "{html}");
        assert!(
            html.contains("src=\"data:image/png;base64,cG5n\""),
            "{html}"
        );
        assert!(html.contains("aria-hidden=\"true\""), "{html}");
        let style = "style=\"object-fit: contain; background-color: #4a5560;\"";
        assert!(html.contains(style), "{html}");
        assert!(!html.contains("<svg"), "{html}");
    }

    #[test]
    fn a_hidden_grid_draws_only_the_background() {
        let mut preview = stone_preview(GridLineStyle::Line);
        preview.grid.visible = false;
        let html = render(preview, "m1");
        assert!(!html.contains("pattern"), "{html}");
        assert!(html.contains("fill=\"#4a5560\""), "{html}");
    }
}
