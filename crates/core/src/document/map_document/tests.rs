use uuid::Uuid;

use super::*;
use crate::document::{LayerName, MAP_BACKGROUND_DEFAULT};
use crate::geometry::{ShapeGeometry, WorldPoint};

const SCHEMA_1_JSON: &str = r##"{"schema_version":1,"name":"Cripta do Rei Afogado","grid":{"color":"#000000","opacity":0.25,"thickness":0.02,"style":"line","visible":true},"background":"#d9cfb8"}"##;

const REFERENCE_JSON: &str = r##"{"schema_version":3,"name":"Cripta do Rei Afogado","grid":{"color":"#000000","opacity":0.25,"thickness":0.02,"style":"line","visible":true},"background":"#d9cfb8","layers":[{"id":"00000000-0000-7000-8000-000000000001","name":"Chão","visible":true,"locked":false,"opacity":1.0,"content":{"kind":"floor","shapes":[]}}]}"##;

const EMPTY_FLOOR: &str = r#""content":{"kind":"floor","shapes":[]}"#;

fn crypt() -> MapDocument {
    MapDocument::new(DocumentName::new("Cripta do Rei Afogado").unwrap())
}

fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).unwrap()
}

fn shape(id: u128, geometry: ShapeGeometry) -> AreaFill {
    let id = ShapeId::from_uuid(Uuid::from_u128(id));
    AreaFill::new(id, geometry, Some(Color::rgb(0x8a, 0x82, 0x73)), None)
}

fn room() -> AreaFill {
    let corners = WorldRect::from_corners(point(1.0, 1.0), point(9.0, 7.0));
    shape(1, ShapeGeometry::rect(corners).unwrap())
}

fn well() -> AreaFill {
    shape(
        2,
        ShapeGeometry::ellipse(point(12.0, 4.0), 1.0, 1.0).unwrap(),
    )
}

fn layer_with(id: u128, shapes: Vec<AreaFill>) -> Layer {
    let mut layer = Layer::floor(
        LayerId::from_uuid(Uuid::from_u128(id)),
        LayerName::new("Chão").unwrap(),
    );
    *layer.shapes_mut() = shapes;
    layer
}

fn crypt_with(layers: Vec<Layer>) -> MapDocument {
    let mut map = crypt();
    *map.layers_mut() = layers;
    map
}

fn read(json: &str) -> Result<MapDocument, serde_json::Error> {
    serde_json::from_str(json)
}

#[test]
fn new_document_has_one_empty_visible_unlocked_opaque_floor() {
    let map = MapDocument::new(DocumentName::new("Taverna").unwrap());
    assert_eq!(map.layers().len(), 1, "{:?}", map.layers());
    let floor = &map.layers()[0];
    assert_eq!(floor.id(), LayerId::FIRST);
    assert_eq!(floor.name().as_str(), "Chão");
    assert!(floor.visible() && !floor.locked());
    assert_eq!(floor.opacity().get(), 1.0);
    assert_eq!(floor.shapes(), []);
}

#[test]
fn new_document_serializes_to_the_reference_json() {
    assert_eq!(serde_json::to_string(&crypt()).unwrap(), REFERENCE_JSON);
}

#[test]
fn reference_json_reads_back_the_same_document() {
    let read = read(REFERENCE_JSON).unwrap();
    assert_eq!(read, crypt());
    assert_eq!(serde_json::to_string(&read).unwrap(), REFERENCE_JSON);
}

#[test]
fn schema_1_json_opens_as_current_schema_with_the_floor_layer() {
    let migrated = read(SCHEMA_1_JSON).unwrap();
    assert_eq!(migrated, crypt());
    assert_eq!(migrated.schema_version().get(), 3);
    assert_eq!(serde_json::to_string(&migrated).unwrap(), REFERENCE_JSON);
}

#[test]
fn schema_2_shape_opens_with_its_fill_on_and_writes_back_as_schema_3() {
    let shape = r##"{"id":"00000000-0000-0000-0000-000000000001","geometry":{"kind":"rect","min":[1.0,1.0],"max":[9.0,7.0]},"fill":"#8a8273","stroke":null}"##;
    let json = REFERENCE_JSON
        .replace(r#""schema_version":3"#, r#""schema_version":2"#)
        .replace(r#""shapes":[]"#, &format!(r#""shapes":[{shape}]"#));
    let migrated = read(&json).unwrap();
    let fill = migrated.layers()[0].shapes()[0].fill();
    assert_eq!(fill, Some(Color::rgb(0x8a, 0x82, 0x73)));
    let written = serde_json::to_string(&migrated).unwrap();
    assert!(written.starts_with(r#"{"schema_version":3,"#), "{written}");
}

#[test]
fn document_with_shapes_round_trips() {
    let map = crypt_with(vec![layer_with(1, vec![room(), well()])]);
    let json = serde_json::to_string(&map).unwrap();
    assert_eq!(read(&json).unwrap(), map);
}

#[test]
fn empty_layer_list_is_valid() {
    let json = SCHEMA_1_JSON
        .replace(r#""schema_version":1"#, r#""schema_version":2"#)
        .replace(r##""#d9cfb8"}"##, r##""#d9cfb8","layers":[]}"##);
    assert_eq!(read(&json).unwrap().layers(), []);
}

#[test]
fn new_document_has_current_schema_default_grid_and_parchment() {
    let map = crypt();
    assert_eq!(map.schema_version().get(), 3);
    assert_eq!(map.grid(), GridSettings::default());
    assert_eq!(map.background(), MAP_BACKGROUND_DEFAULT);
}

#[test]
fn schema_2_without_layers_is_refused() {
    let json = SCHEMA_1_JSON.replace(r#""schema_version":1"#, r#""schema_version":2"#);
    let refused = read(&json).unwrap_err();
    assert!(
        refused
            .to_string()
            .contains("map document schema_version 2 needs layers"),
        "{refused}"
    );
}

#[test]
fn schema_1_with_layers_is_refused() {
    let json = REFERENCE_JSON.replace(r#""schema_version":3"#, r#""schema_version":1"#);
    let refused = read(&json).unwrap_err();
    assert!(
        refused
            .to_string()
            .contains("map document schema_version 1 has no layers"),
        "{refused}"
    );
}

#[test]
fn future_schema_version_in_json_is_refused_citing_it() {
    let json = REFERENCE_JSON.replace(r#""schema_version":3"#, r#""schema_version":4"#);
    let refused = read(&json).unwrap_err();
    assert!(
        refused.to_string().contains("must be <= 3, got 4"),
        "{refused}"
    );
}

#[test]
fn schema_version_zero_in_json_is_refused() {
    let json = SCHEMA_1_JSON.replace(r#""schema_version":1"#, r#""schema_version":0"#);
    let refused = read(&json).unwrap_err();
    assert!(
        refused.to_string().contains("must be 1..=3, got 0"),
        "{refused}"
    );
}

#[test]
fn two_layers_with_the_same_id_are_refused_citing_it() {
    let map = crypt_with(vec![layer_with(7, Vec::new()), layer_with(7, Vec::new())]);
    let json = serde_json::to_string(&map).unwrap();
    let refused = read(&json).unwrap_err();
    assert!(
        refused.to_string().contains(&format!(
            "map document has duplicate layer id {}",
            Uuid::from_u128(7)
        )),
        "{refused}"
    );
}

#[test]
fn same_shape_id_in_two_layers_is_refused_citing_it() {
    let map = crypt_with(vec![
        layer_with(1, vec![room()]),
        layer_with(2, vec![room()]),
    ]);
    let json = serde_json::to_string(&map).unwrap();
    let refused = read(&json).unwrap_err();
    assert!(
        refused.to_string().contains(&format!(
            "map document has duplicate shape id {}",
            Uuid::from_u128(1)
        )),
        "{refused}"
    );
}

#[test]
fn same_shape_id_twice_in_one_layer_is_refused() {
    let map = crypt_with(vec![layer_with(1, vec![room(), room()])]);
    let json = serde_json::to_string(&map).unwrap();
    assert!(
        read(&json)
            .unwrap_err()
            .to_string()
            .contains("duplicate shape id")
    );
}

#[test]
fn invalid_polygon_inside_the_document_fails_to_read() {
    let polygon = r##"{"id":"00000000-0000-0000-0000-000000000009","geometry":{"kind":"polygon","points":[[0,0],[1,1]]},"fill":"#000000","stroke":null}"##;
    let json = REFERENCE_JSON.replace(r#""shapes":[]"#, &format!(r#""shapes":[{polygon}]"#));
    let refused = read(&json).unwrap_err();
    assert!(
        refused
            .to_string()
            .contains("polygon must have >= 3 distinct points, got 2"),
        "{refused}"
    );
}

#[test]
fn unknown_field_in_a_layer_is_refused() {
    let json = REFERENCE_JSON.replace(EMPTY_FLOOR, &format!(r#"{EMPTY_FLOOR},"blend":"multiply""#));
    let refused = read(&json).unwrap_err();
    assert!(refused.to_string().contains("blend"), "{refused}");
}

#[test]
fn content_bounds_without_shapes_is_none() {
    assert_eq!(crypt().content_bounds(), None);
}

#[test]
fn content_bounds_joins_the_shapes_of_visible_layers() {
    let map = crypt_with(vec![
        layer_with(1, vec![room()]),
        layer_with(2, vec![well()]),
    ]);
    let expected = WorldRect::from_corners(point(1.0, 1.0), point(13.0, 7.0));
    assert_eq!(map.content_bounds(), Some(expected));
}

#[test]
fn content_bounds_skips_hidden_layers() {
    let mut hidden = layer_with(2, vec![well()]);
    hidden.set_visible(false);
    let map = crypt_with(vec![layer_with(1, vec![room()]), hidden]);
    let expected = WorldRect::from_corners(point(1.0, 1.0), point(9.0, 7.0));
    assert_eq!(map.content_bounds(), Some(expected));
}

#[test]
fn layer_finds_by_id_and_misses_unknown_id() {
    let map = crypt_with(vec![layer_with(1, Vec::new()), layer_with(2, vec![well()])]);
    let second = LayerId::from_uuid(Uuid::from_u128(2));
    assert_eq!(
        map.layer(second).map(Layer::shapes),
        Some([well()].as_slice())
    );
    assert!(map.layer(LayerId::FIRST).is_none());
}

#[test]
fn layer_mut_reaches_the_layer_by_id() {
    let mut map = crypt();
    map.layer_mut(LayerId::FIRST).unwrap().set_locked(true);
    assert!(map.layer(LayerId::FIRST).unwrap().locked());
    assert!(map.layer_mut(LayerId::from_uuid(Uuid::nil())).is_none());
}

#[test]
fn name_trims_the_ends() {
    assert_eq!(
        DocumentName::new("  Taverna  ").unwrap().as_str(),
        "Taverna"
    );
}

#[test]
fn empty_or_blank_name_refuses_with_length_zero() {
    for text in ["", "   "] {
        let refused = DocumentName::new(text).unwrap_err();
        assert_eq!(refused, DocumentNameError::Length { length: 0 });
        assert_eq!(
            refused.to_string(),
            "map name must have 1..=120 characters after trimming, got 0"
        );
    }
}

#[test]
fn name_of_121_chars_refuses_citing_121() {
    let refused = DocumentName::new(&"a".repeat(121)).unwrap_err();
    assert_eq!(refused, DocumentNameError::Length { length: 121 });
    assert!(refused.to_string().ends_with("got 121"), "{refused}");
}

#[test]
fn name_counts_chars_not_bytes() {
    assert!(DocumentName::new(&"é".repeat(120)).is_ok());
}

#[test]
fn blank_name_in_json_is_refused() {
    let json = REFERENCE_JSON.replace("Cripta do Rei Afogado", "  ");
    let refused = read(&json).unwrap_err();
    assert!(refused.to_string().contains("got 0"), "{refused}");
}

#[test]
fn rename_changes_only_the_name() {
    let mut map = crypt();
    map.rename(DocumentName::new("Taverna").unwrap());
    let expected = MapDocument {
        name: DocumentName::new("Taverna").unwrap(),
        ..crypt()
    };
    assert_eq!(map, expected);
}
