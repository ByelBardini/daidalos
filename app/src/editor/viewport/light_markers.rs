//! O marcador de cada ponto de luz, por cima do grid e fora do `g.lighting`:
//! guia só do editor, desenhada com a iluminação ligada ou não.

use std::rc::Rc;

use daidalos_core::document::{Layer, MapDocument, PointLight};
use dioxus::prelude::*;

use crate::editor::camera::Camera;

/// Raio do marcador, em pixels de tela (não escala com o zoom).
pub(super) const MARKER_RADIUS_PX: f32 = 8.0;

/// Um círculo da cor de cada luz das camadas visíveis; sem luz, nada.
#[component]
pub(super) fn LightMarkers(camera: Camera, document: Rc<MapDocument>) -> Element {
    let lights = document
        .layers()
        .iter()
        .filter(|layer| layer.visible())
        .flat_map(Layer::lights);
    let markers: Vec<_> = lights.filter_map(|light| marker(camera, light)).collect();
    if markers.is_empty() {
        return rsx! {};
    }
    rsx! {
        g { class: "light-markers",
            for (index, (x, y, fill)) in markers.into_iter().enumerate() {
                circle {
                    key: "{index}",
                    class: "light-marker",
                    cx: "{x}",
                    cy: "{y}",
                    r: "{MARKER_RADIUS_PX}",
                    fill,
                }
            }
        }
    }
}

/// Posição na tela e cor; luz fora do mundo representável fica sem marcador.
fn marker(camera: Camera, light: &PointLight) -> Option<(f32, f32, String)> {
    let at = camera
        .world_to_screen(light.position)
        .inspect_err(|error| tracing::warn!(%error, "light outside the representable world"))
        .ok()?;
    Some((at.x(), at.y(), light.source.color.to_hex()))
}

#[cfg(test)]
mod tests {
    use daidalos_core::commands::EditCommand;
    use daidalos_core::document::{DocumentName, LayerId, LightId, LightSource};
    use daidalos_core::geometry::{PixelsPerCell, WorldPoint};
    use uuid::Uuid;

    use super::*;

    fn lit_map(after: Vec<EditCommand>) -> MapDocument {
        let mut map = MapDocument::new(DocumentName::new("Cripta").expect("valid name"));
        let light = PointLight {
            id: LightId::from_uuid(Uuid::from_u128(1)),
            position: WorldPoint::new(2.0, 3.0).expect("finite"),
            source: LightSource::DEFAULT,
        };
        let add = EditCommand::AddLights {
            layer: LayerId::FOURTH,
            lights: vec![light],
        };
        for command in std::iter::once(add).chain(after) {
            command.apply(&mut map).expect("the test command applies");
        }
        map
    }

    #[component]
    fn Markers(document: Rc<MapDocument>) -> Element {
        let origin = WorldPoint::new(0.0, 0.0).expect("finite");
        let camera = Camera::new(origin, PixelsPerCell::DEFAULT);
        rsx! { LightMarkers { camera, document } }
    }

    fn render(map: MapDocument) -> String {
        let props = MarkersProps {
            document: Rc::new(map),
        };
        let mut dom = VirtualDom::new_with_props(Markers, props);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn each_light_gets_a_dot_of_its_color_at_its_place() {
        let html = render(lit_map(Vec::new()));
        assert!(
            html.contains("class=\"light-marker\" cx=\"140\" cy=\"210\" r=\"8\" fill=\"#ffd9a0\""),
            "{html}"
        );
    }

    #[test]
    fn a_locked_layer_keeps_the_dot_and_a_hidden_one_loses_it() {
        let locked = EditCommand::SetLayerLocked {
            id: LayerId::FOURTH,
            locked: true,
        };
        assert!(render(lit_map(vec![locked])).contains("light-marker"));
        let hidden = EditCommand::SetLayerVisible {
            id: LayerId::FOURTH,
            visible: false,
        };
        assert!(!render(lit_map(vec![hidden])).contains("light-marker"));
    }
}
