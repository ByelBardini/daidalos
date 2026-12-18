use daidalos_core::commands::EditCommand;
use daidalos_core::document::{
    Ambient, DocumentName, GridSettings, LayerId, LightId, LightSource, LightingSettings, Opacity,
    PointLight,
};
use daidalos_core::geometry::{PixelsPerCell, WorldPoint, WorldRect};
use serde_json::{Value, json};

use super::*;
use crate::editor::viewport::{SelectionView, Viewport, ViewportProps};

fn note(id: u32, x: f32, y: f32, color: &str) -> Value {
    json!({
        "id": format!("00000000-0000-0000-0000-{id:012}"),
        "position": [x, y],
        "text": "",
        "icon": "note",
        "color": color,
    })
}

/// Mapa novo com cada lista de notas numa camada de Notas, de baixo para cima
/// (a primeira é a "Notas" do mapa novo, `LayerId::FIFTH`).
fn map_with(layers: &[Vec<Value>]) -> MapDocument {
    let new = MapDocument::new(DocumentName::new("Cripta").expect("valid name"));
    let mut json = serde_json::to_value(&new).expect("a new map serializes");
    let all = json["layers"].as_array_mut().expect("layers is an array");
    let template = all.pop().expect("a new map has the notes layer");
    for (index, notes) in layers.iter().enumerate() {
        let mut layer = template.clone();
        if index > 0 {
            layer["id"] = json!(format!("00000000-0000-0000-0000-{:012}", 900 + index));
        }
        layer["content"]["notes"] = Value::Array(notes.clone());
        all.push(layer);
    }
    serde_json::from_value(json).expect("the test map is valid")
}

fn applied(mut map: MapDocument, command: EditCommand) -> MapDocument {
    command.apply(&mut map).expect("the test command applies");
    map
}

fn camera(zoom: f32) -> Camera {
    let origin = WorldPoint::new(0.0, 0.0).expect("finite");
    Camera::new(origin, PixelsPerCell::new(zoom).expect("zoom in range"))
}

fn size() -> ViewportSize {
    ViewportSize::new(956.0, 718.0).expect("valid size")
}

#[component]
fn Pins(camera: Camera, document: Rc<MapDocument>) -> Element {
    rsx! { NotePins { camera, size: size(), document } }
}

fn render_at(map: MapDocument, zoom: f32) -> String {
    let props = PinsProps {
        camera: camera(zoom),
        document: Rc::new(map),
    };
    let mut dom = VirtualDom::new_with_props(Pins, props);
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

fn render(map: MapDocument) -> String {
    render_at(map, 70.0)
}

#[test]
fn two_notes_get_pins_numbered_1_and_2_each_in_its_color() {
    let notes = vec![note(1, 2.0, 3.0, "#d9573b"), note(2, 5.0, 4.0, "#8fae6b")];
    let html = render(map_with(&[notes]));
    let first = html.find("translate(125 195)").expect("first pin");
    let second = html.find("translate(335 265)").expect("second pin");
    let (one, two) = (&html[first..second], &html[second..]);
    assert!(
        one.contains("fill=\"#d9573b\"") && one.contains(">1</text>"),
        "{html}"
    );
    assert!(
        two.contains("fill=\"#8fae6b\"") && two.contains(">2</text>"),
        "{html}"
    );
}

#[test]
fn the_pin_measures_30_px_at_25_and_at_400_percent() {
    // (zoom, y da nota, o canto do pino na tela): o lado não muda com o zoom.
    const CASES: [(f32, f32, &str); 2] = [
        (17.5, 3.0, "translate(20 37.5)"),
        (280.0, 1.0, "translate(545 265)"),
    ];
    let body = "class=\"note-pin__body\" width=\"30\" height=\"30\"";
    for (zoom, y, place) in CASES {
        let html = render_at(map_with(&[vec![note(1, 2.0, y, "#d9573b")]]), zoom);
        assert!(
            html.contains(place) && html.contains(body),
            "{zoom}: {html}"
        );
    }
}

#[test]
fn the_icon_is_the_outline_of_the_core() {
    let html = render(map_with(&[vec![note(1, 2.0, 3.0, "#d9573b")]]));
    let expected = outline_path(daidalos_core::document::NoteIcon::Note.outline());
    assert!(expected.starts_with('M'));
    assert!(html.contains(&format!("d=\"{expected}\"")), "{html}");
}

#[test]
fn an_outline_writes_moves_lines_and_closes() {
    use daidalos_core::document::OutlineStep::{Close, LineTo, MoveTo};
    let steps = [MoveTo { x: 5.0, y: 3.0 }, LineTo { x: 19.5, y: 3.0 }, Close];
    assert_eq!(outline_path(&steps), "M5 3L19.5 3Z");
}

#[test]
fn a_hidden_layer_draws_nothing_and_the_one_above_keeps_its_number() {
    let map = map_with(&[
        vec![note(1, 2.0, 3.0, "#d9573b")],
        vec![note(2, 5.0, 4.0, "#8fae6b")],
    ]);
    let hide = EditCommand::SetLayerVisible {
        id: LayerId::FIFTH,
        visible: false,
    };
    let html = render(applied(map, hide));
    assert!(
        !html.contains("#d9573b") && !html.contains(">1</text>"),
        "{html}"
    );
    assert!(html.contains(">2</text>"), "{html}");
}

#[test]
fn a_locked_layer_keeps_its_pins() {
    let lock = EditCommand::SetLayerLocked {
        id: LayerId::FIFTH,
        locked: true,
    };
    let map = map_with(&[vec![note(1, 2.0, 3.0, "#d9573b")]]);
    assert!(render(applied(map, lock)).contains("class=\"note-pin\""));
}

#[test]
fn the_pin_takes_the_opacity_of_its_layer() {
    let half = EditCommand::SetLayerOpacity {
        id: LayerId::FIFTH,
        opacity: Opacity::new(0.5).expect("in range"),
    };
    let html = render(applied(
        map_with(&[vec![note(1, 2.0, 3.0, "#d9573b")]]),
        half,
    ));
    assert!(html.contains("opacity=\"0.5\""), "{html}");
}

#[test]
fn a_pin_out_of_view_stays_out_of_the_svg() {
    let notes = vec![note(1, 2.0, 3.0, "#d9573b"), note(2, 40.0, 3.0, "#8fae6b")];
    let html = render(map_with(&[notes]));
    assert_eq!(html.matches("class=\"note-pin\"").count(), 1, "{html}");
    assert!(!html.contains("#8fae6b"), "{html}");
}

#[test]
fn culling_uses_the_box_of_the_pin_with_its_badge() {
    // Tela de 956 × 718 a 70 px: as células visíveis vão de (0, 0) a (980, 770).
    // Cada caso: o centro do pino na tela e se a caixa dele ainda as toca.
    const CASES: [(f32, f32, bool); 8] = [
        (-23.0, 300.0, true),
        (-25.0, 300.0, false),
        (994.0, 300.0, true),
        (997.0, 300.0, false),
        (300.0, -14.0, true),
        (300.0, -17.0, false),
        (300.0, 793.0, true),
        (300.0, 795.0, false),
    ];
    for (x, y, drawn) in CASES {
        let html = render(map_with(&[vec![note(1, x / 70.0, y / 70.0, "#d9573b")]]));
        assert_eq!(html.contains("note-pin"), drawn, "({x}, {y}): {html}");
    }
}

#[test]
fn a_three_digit_number_gets_a_wider_badge() {
    assert_eq!(badge_width(1), 19.0);
    assert_eq!(badge_width(99), 19.0);
    assert_eq!(badge_width(100), 26.0);
}

#[test]
fn a_map_without_notes_draws_no_group() {
    assert!(!render(map_with(&[Vec::new()])).contains("note-pin"));
}

#[test]
fn pins_come_after_lighting_grid_and_light_markers_and_before_the_selection() {
    let settings = LightingSettings {
        enabled: true,
        ambient: Ambient::default(),
    };
    let map = map_with(&[vec![note(1, 2.0, 3.0, "#d9573b")]]);
    let map = applied(map, EditCommand::SetLighting { settings });
    let light = PointLight {
        id: LightId::from_uuid(uuid::Uuid::from_u128(7)),
        position: WorldPoint::new(2.0, 3.0).expect("finite"),
        source: LightSource::DEFAULT,
    };
    let add = EditCommand::AddLights {
        layer: LayerId::FOURTH,
        lights: vec![light],
    };
    let map = applied(map, add);
    let at = WorldPoint::new(1.0, 1.0).expect("finite");
    let selection = SelectionView {
        bounds: Some(WorldRect::from_corners(
            at,
            WorldPoint::new(3.0, 3.0).expect("finite"),
        )),
        ..SelectionView::default()
    };
    let props = ViewportProps::builder()
        .camera(camera(70.0))
        .size(size())
        .grid(GridSettings::default())
        .document(Some(Rc::new(map)))
        .selection(Some(selection))
        .build();
    let mut dom = VirtualDom::new_with_props(Viewport, props);
    dom.rebuild_in_place();
    let html = dioxus_ssr::render(&dom);
    let at = |class: &str| html.find(class).expect("the class is in the svg");
    assert!(at("class=\"lighting\"") < at("class=\"viewport-grid\""));
    assert!(at("class=\"viewport-grid\"") < at("class=\"light-markers\""));
    assert!(at("class=\"light-markers\"") < at("class=\"note-pins\""));
    assert!(at("class=\"note-pins\"") < at("class=\"selection-overlay\""));
}
