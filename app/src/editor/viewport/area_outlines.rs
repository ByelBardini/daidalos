//! O contorno tracejado de cada área de luz, por cima do grid e fora do
//! `g.lighting`: guia só do editor, desenhada com a iluminação ligada ou não.

use std::rc::Rc;

use daidalos_core::document::{Layer, LightArea, MapDocument};
use dioxus::prelude::*;

use super::ScreenShape;
use super::shape_layer::screen_shape;
use crate::editor::camera::Camera;

/// Um contorno por área das camadas visíveis; sem área, nada.
#[component]
pub(super) fn AreaOutlines(camera: Camera, document: Rc<MapDocument>) -> Element {
    let areas = document
        .layers()
        .iter()
        .filter(|layer| layer.visible())
        .flat_map(Layer::areas);
    let outlines: Vec<_> = areas.filter_map(|area| outline(camera, area)).collect();
    if outlines.is_empty() {
        return rsx! {};
    }
    rsx! {
        g { class: "area-outlines",
            for (index, outline) in outlines.into_iter().enumerate() {
                AreaOutline { key: "{index}", outline }
            }
        }
    }
}

/// A forma na tela; área fora do mundo representável fica sem contorno.
fn outline(camera: Camera, area: &LightArea) -> Option<ScreenShape> {
    screen_shape(camera, area.geometry.view())
        .inspect_err(|error| tracing::warn!(%error, "area outside the representable world"))
        .ok()
}

#[component]
fn AreaOutline(outline: ScreenShape) -> Element {
    match outline {
        ScreenShape::Rect {
            x,
            y,
            width,
            height,
        } => rsx! {
            rect { class: "area-outline", x: "{x}", y: "{y}", width: "{width}", height: "{height}" }
        },
        ScreenShape::Ellipse { cx, cy, rx, ry } => rsx! {
            ellipse { class: "area-outline", cx: "{cx}", cy: "{cy}", rx: "{rx}", ry: "{ry}" }
        },
        ScreenShape::Polygon { points } => rsx! {
            polygon { class: "area-outline", points }
        },
    }
}

#[cfg(test)]
mod tests {
    use daidalos_core::commands::EditCommand;
    use daidalos_core::document::{AreaEffect, AreaId, DocumentName, LayerId};
    use daidalos_core::geometry::{PixelsPerCell, ShapeGeometry, WorldPoint, WorldRect};
    use uuid::Uuid;

    use super::*;

    fn point(x: f32, y: f32) -> WorldPoint {
        WorldPoint::new(x, y).expect("finite")
    }

    fn area(id: u128, geometry: ShapeGeometry) -> LightArea {
        LightArea {
            id: AreaId::from_uuid(Uuid::from_u128(id)),
            geometry,
            effect: AreaEffect::MagicDarkness,
        }
    }

    /// Um retângulo, uma elipse e um triângulo na camada de Iluminação.
    fn dark_map(after: Vec<EditCommand>) -> MapDocument {
        let mut map = MapDocument::new(DocumentName::new("Cripta").expect("valid name"));
        let bounds = WorldRect::from_corners(point(1.0, 1.0), point(3.0, 2.0));
        let triangle = vec![point(0.0, 0.0), point(1.0, 0.0), point(1.0, 1.0)];
        let add = EditCommand::AddAreas {
            layer: LayerId::FOURTH,
            areas: vec![
                area(1, ShapeGeometry::rect(bounds).expect("has area")),
                area(
                    2,
                    ShapeGeometry::ellipse(point(2.0, 2.0), 1.0, 0.5).expect("has area"),
                ),
                area(3, ShapeGeometry::polygon(triangle).expect("has area")),
            ],
        };
        for command in std::iter::once(add).chain(after) {
            command.apply(&mut map).expect("the test command applies");
        }
        map
    }

    #[component]
    fn Outlines(document: Rc<MapDocument>) -> Element {
        let camera = Camera::new(point(0.0, 0.0), PixelsPerCell::DEFAULT);
        rsx! { AreaOutlines { camera, document } }
    }

    fn render(map: MapDocument) -> String {
        let props = OutlinesProps {
            document: Rc::new(map),
        };
        let mut dom = VirtualDom::new_with_props(Outlines, props);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn each_shape_gets_its_outline_at_its_place() {
        let html = render(dark_map(Vec::new()));
        for present in [
            "<rect class=\"area-outline\" x=\"70\" y=\"70\" width=\"140\" height=\"70\"",
            "<ellipse class=\"area-outline\" cx=\"140\" cy=\"140\" rx=\"70\" ry=\"35\"",
            "<polygon class=\"area-outline\" points=\"",
        ] {
            assert!(html.contains(present), "{present}: {html}");
        }
    }

    #[test]
    fn a_locked_layer_keeps_the_outlines_and_a_hidden_one_loses_them() {
        let locked = EditCommand::SetLayerLocked {
            id: LayerId::FOURTH,
            locked: true,
        };
        assert!(render(dark_map(vec![locked])).contains("area-outline"));
        let hidden = EditCommand::SetLayerVisible {
            id: LayerId::FOURTH,
            visible: false,
        };
        assert!(!render(dark_map(vec![hidden])).contains("area-outline"));
    }
}
