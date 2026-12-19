use uuid::Uuid;

use super::*;
use crate::document::AreaFill;
use crate::document::{
    LayerName, MAP_BACKGROUND_DEFAULT, Opening, OpeningId, OpeningKind, OpeningSprite,
    OpeningWidth, Paint, SegmentFraction, Wall, WallId, WallThickness,
};
use crate::geometry::{ShapeGeometry, WorldPoint};

const SCHEMA_1_JSON: &str = r##"{"schema_version":1,"name":"Cripta do Rei Afogado","grid":{"color":"#000000","opacity":0.25,"thickness":0.02,"style":"line","visible":true},"background":"#d9cfb8"}"##;

const REFERENCE_JSON: &str = r##"{"schema_version":12,"name":"Cripta do Rei Afogado","grid":{"color":"#000000","opacity":0.25,"thickness":0.02,"style":"line","visible":true},"background":"#d9cfb8","lighting":{"enabled":false,"ambient":{"color":"#1b2440","darkness":0.7}},"export_area":null,"layers":[{"id":"00000000-0000-7000-8000-000000000001","name":"Chão","visible":true,"locked":false,"opacity":1.0,"content":{"kind":"floor","shapes":[]}},{"id":"00000000-0000-7000-8000-000000000002","name":"Paredes","visible":true,"locked":false,"opacity":1.0,"content":{"kind":"walls","walls":[]}},{"id":"00000000-0000-7000-8000-000000000003","name":"Objetos","visible":true,"locked":false,"opacity":1.0,"content":{"kind":"objects","objects":[]}},{"id":"00000000-0000-7000-8000-000000000004","name":"Iluminação","visible":true,"locked":false,"opacity":1.0,"content":{"kind":"lighting","lights":[],"areas":[]}},{"id":"00000000-0000-7000-8000-000000000005","name":"Notas","visible":true,"locked":false,"opacity":1.0,"content":{"kind":"notes","notes":[]}}]}"##;

const SCHEMA_5_JSON: &str = r##"{"schema_version":5,"name":"Cripta do Rei Afogado","grid":{"color":"#000000","opacity":0.25,"thickness":0.02,"style":"line","visible":true},"background":"#d9cfb8","layers":[{"id":"00000000-0000-7000-8000-000000000001","name":"Chão","visible":true,"locked":false,"opacity":1.0,"content":{"kind":"floor","shapes":[]}},{"id":"00000000-0000-7000-8000-000000000002","name":"Paredes","visible":true,"locked":false,"opacity":1.0,"content":{"kind":"walls","walls":[]}}]}"##;

const FLOOR_ONLY_JSON: &str = r##"{"schema_version":12,"name":"Cripta do Rei Afogado","grid":{"color":"#000000","opacity":0.25,"thickness":0.02,"style":"line","visible":true},"background":"#d9cfb8","lighting":{"enabled":false,"ambient":{"color":"#1b2440","darkness":0.7}},"export_area":null,"layers":[{"id":"00000000-0000-7000-8000-000000000001","name":"Chão","visible":true,"locked":false,"opacity":1.0,"content":{"kind":"floor","shapes":[]}}]}"##;

const SCHEMA_4_JSON: &str = r##"{"schema_version":4,"name":"Cripta do Rei Afogado","grid":{"color":"#000000","opacity":0.25,"thickness":0.02,"style":"line","visible":true},"background":"#d9cfb8","layers":[{"id":"00000000-0000-7000-8000-000000000001","name":"Chão","visible":true,"locked":false,"opacity":1.0,"content":{"kind":"floor","shapes":[]}}]}"##;

const EMPTY_FLOOR: &str = r#""content":{"kind":"floor","shapes":[]}"#;

fn crypt() -> MapDocument {
    MapDocument::new(DocumentName::new("Cripta do Rei Afogado").unwrap())
}

fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).unwrap()
}

fn shape(id: u128, geometry: ShapeGeometry) -> AreaFill {
    let id = ShapeId::from_uuid(Uuid::from_u128(id));
    AreaFill::new(
        id,
        geometry,
        Some(Paint::Solid(Color::rgb(0x8a, 0x82, 0x73))),
        None,
    )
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

fn floor_only() -> MapDocument {
    crypt_with(vec![Layer::first_floor()])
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
fn new_document_has_floor_walls_objects_lighting_and_notes_from_bottom_to_top() {
    let map = MapDocument::new(DocumentName::new("Taverna").unwrap());
    let ids: Vec<_> = map.layers().iter().map(Layer::id).collect();
    assert_eq!(
        ids,
        [
            LayerId::FIRST,
            LayerId::SECOND,
            LayerId::THIRD,
            LayerId::FOURTH,
            LayerId::FIFTH
        ]
    );
    let names: Vec<_> = map
        .layers()
        .iter()
        .map(|layer| layer.name().as_str())
        .collect();
    assert_eq!(names, ["Chão", "Paredes", "Objetos", "Iluminação", "Notas"]);
}

#[test]
fn new_document_layers_are_empty_visible_unlocked_and_opaque() {
    let map = MapDocument::new(DocumentName::new("Taverna").unwrap());
    for layer in map.layers() {
        assert!(layer.visible() && !layer.locked());
        assert_eq!(layer.opacity().get(), 1.0);
        assert_eq!(
            (layer.shapes(), layer.walls()),
            ([].as_slice(), [].as_slice())
        );
        assert_eq!(layer.objects(), []);
    }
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
    assert_eq!(migrated, floor_only());
    assert_eq!(migrated.schema_version().get(), 12);
    assert_eq!(serde_json::to_string(&migrated).unwrap(), FLOOR_ONLY_JSON);
}

#[test]
fn schema_2_shape_opens_with_its_fill_on_and_writes_back_as_schema_11() {
    let shape = r##"{"id":"00000000-0000-0000-0000-000000000001","geometry":{"kind":"rect","min":[1.0,1.0],"max":[9.0,7.0]},"fill":"#8a8273","stroke":null}"##;
    let json = SCHEMA_4_JSON
        .replace(r#""schema_version":4"#, r#""schema_version":2"#)
        .replace(r#""shapes":[]"#, &format!(r#""shapes":[{shape}]"#));
    let migrated = read(&json).unwrap();
    let fill = migrated.layers()[0].shapes()[0].fill();
    assert_eq!(fill, Some(&Paint::Solid(Color::rgb(0x8a, 0x82, 0x73))));
    let written = serde_json::to_string(&migrated).unwrap();
    assert!(written.starts_with(r#"{"schema_version":12,"#), "{written}");
}

const SCHEMA_3_SHAPE: &str = r##"{"id":"00000000-0000-0000-0000-000000000001","geometry":{"kind":"rect","min":[1.0,1.0],"max":[9.0,7.0]},"fill":"#8a8273","stroke":{"color":"#5b564d","width":0.1}}"##;

fn schema_3_document(shape: &str) -> String {
    SCHEMA_4_JSON
        .replace(r#""schema_version":4"#, r#""schema_version":3"#)
        .replace(r#""shapes":[]"#, &format!(r#""shapes":[{shape}]"#))
}

#[test]
fn schema_3_shape_migrates_to_solid_paints_with_the_same_color_and_width() {
    let migrated = read(&schema_3_document(SCHEMA_3_SHAPE)).unwrap();
    assert_eq!(migrated.schema_version().get(), 12);
    let shape = &migrated.layers()[0].shapes()[0];
    assert_eq!(
        shape.fill(),
        Some(&Paint::Solid(Color::rgb(0x8a, 0x82, 0x73)))
    );
    let stroke = shape.stroke().unwrap();
    assert_eq!(stroke.paint, Paint::Solid(Color::rgb(0x5b, 0x56, 0x4d)));
    assert_eq!(stroke.width.get(), 0.1);
}

#[test]
fn schema_3_shape_without_fill_nor_stroke_migrates_without_paint() {
    let shape = SCHEMA_3_SHAPE
        .replace(r##""fill":"#8a8273""##, r#""fill":null"#)
        .replace(
            r##""stroke":{"color":"#5b564d","width":0.1}"##,
            r#""stroke":null"#,
        );
    let migrated = read(&schema_3_document(&shape)).unwrap();
    let shape = &migrated.layers()[0].shapes()[0];
    assert!(shape.fill().is_none() && shape.stroke().is_none());
}

#[test]
fn schema_3_document_writes_back_as_schema_11_and_reads_the_same() {
    let migrated = read(&schema_3_document(SCHEMA_3_SHAPE)).unwrap();
    let written = serde_json::to_string(&migrated).unwrap();
    assert!(written.starts_with(r#"{"schema_version":12,"#), "{written}");
    assert!(
        written.contains(r##""fill":{"kind":"color","color":"#8a8273"}"##),
        "{written}"
    );
    assert_eq!(read(&written).unwrap(), migrated);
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
    assert_eq!(map.schema_version().get(), 12);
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
    let json = REFERENCE_JSON.replace(r#""schema_version":12"#, r#""schema_version":1"#);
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
    let json = REFERENCE_JSON.replace(r#""schema_version":12"#, r#""schema_version":13"#);
    let refused = read(&json).unwrap_err();
    assert!(
        refused.to_string().contains("must be <= 12, got 13"),
        "{refused}"
    );
}

#[test]
fn schema_version_zero_in_json_is_refused() {
    let json = SCHEMA_1_JSON.replace(r#""schema_version":1"#, r#""schema_version":0"#);
    let refused = read(&json).unwrap_err();
    assert!(
        refused.to_string().contains("must be 1..=12, got 0"),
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

fn wall_with(id: u128, points: &[(f32, f32)], openings: Vec<Opening>) -> Wall {
    let points = points.iter().map(|&(x, y)| point(x, y)).collect();
    Wall::new(
        WallId::from_uuid(Uuid::from_u128(id)),
        points,
        false,
        WallThickness::DEFAULT,
        Paint::Solid(Color::rgb(0x5b, 0x56, 0x4d)),
        openings,
    )
    .unwrap()
}

fn door(id: u128) -> Opening {
    Opening {
        id: OpeningId::from_uuid(Uuid::from_u128(id)),
        kind: OpeningKind::Door,
        segment: 0,
        center: SegmentFraction::MIDDLE,
        width: OpeningWidth::DEFAULT,
        sprite: OpeningSprite::DoorWood,
        open: false,
        flip_x: false,
        flip_y: false,
    }
}

fn walls_layer(id: u128, walls: Vec<Wall>) -> Layer {
    let mut layer = Layer::walls_layer(
        LayerId::from_uuid(Uuid::from_u128(id)),
        LayerName::new("Paredes").unwrap(),
    );
    *layer.walls_mut().unwrap() = walls;
    layer
}

fn hall() -> Wall {
    wall_with(1, &[(2.0, 2.0), (10.0, 2.0), (10.0, 6.0)], vec![door(1)])
}

#[test]
fn schema_4_reference_opens_as_schema_11_with_only_the_floor() {
    let migrated = read(SCHEMA_4_JSON).unwrap();
    assert_eq!(migrated.schema_version().get(), 12);
    assert_eq!(migrated, floor_only());
    assert_eq!(serde_json::to_string(&migrated).unwrap(), FLOOR_ONLY_JSON);
}

#[test]
fn document_with_walls_and_openings_round_trips() {
    let map = crypt_with(vec![
        layer_with(1, vec![room()]),
        walls_layer(2, vec![hall()]),
    ]);
    let json = serde_json::to_string(&map).unwrap();
    assert!(json.contains(r#""kind":"walls","walls":[{"#), "{json}");
    assert_eq!(read(&json).unwrap(), map);
}

#[test]
fn same_wall_id_in_two_layers_is_refused_citing_it() {
    let map = crypt_with(vec![
        walls_layer(1, vec![hall()]),
        walls_layer(2, vec![hall()]),
    ]);
    let json = serde_json::to_string(&map).unwrap();
    let refused = read(&json).unwrap_err();
    assert!(
        refused.to_string().contains(&format!(
            "map document has duplicate wall id {}",
            Uuid::from_u128(1)
        )),
        "{refused}"
    );
}

#[test]
fn same_wall_id_twice_in_one_layer_is_refused() {
    let map = crypt_with(vec![walls_layer(1, vec![hall(), hall()])]);
    let json = serde_json::to_string(&map).unwrap();
    assert!(
        read(&json)
            .unwrap_err()
            .to_string()
            .contains("duplicate wall id")
    );
}

#[test]
fn same_opening_id_in_two_walls_is_refused_citing_it() {
    let other = wall_with(2, &[(0.0, 0.0), (4.0, 0.0)], vec![door(1)]);
    let map = crypt_with(vec![walls_layer(1, vec![hall(), other])]);
    let json = serde_json::to_string(&map).unwrap();
    let refused = read(&json).unwrap_err();
    assert!(
        refused.to_string().contains(&format!(
            "map document has duplicate opening id {}",
            Uuid::from_u128(1)
        )),
        "{refused}"
    );
}

#[test]
fn wall_id_equal_to_a_shape_id_is_not_a_collision() {
    let map = crypt_with(vec![
        layer_with(1, vec![room()]),
        walls_layer(2, vec![hall()]),
    ]);
    let json = serde_json::to_string(&map).unwrap();
    assert!(read(&json).is_ok());
}

#[test]
fn content_bounds_includes_the_wall_points_without_thickness() {
    let map = crypt_with(vec![walls_layer(1, vec![hall()])]);
    let expected = WorldRect::from_corners(point(2.0, 2.0), point(10.0, 6.0));
    assert_eq!(map.content_bounds(), Some(expected));
}

#[test]
fn content_bounds_joins_shapes_and_walls_and_skips_a_hidden_walls_layer() {
    let far = wall_with(3, &[(20.0, 20.0), (30.0, 20.0)], Vec::new());
    let mut hidden = walls_layer(3, vec![far]);
    hidden.set_visible(false);
    let map = crypt_with(vec![
        layer_with(1, vec![room()]),
        walls_layer(2, vec![hall()]),
        hidden,
    ]);
    let expected = WorldRect::from_corners(point(1.0, 1.0), point(10.0, 7.0));
    assert_eq!(map.content_bounds(), Some(expected));
}

mod grouping;
mod lighting;
mod notes;
mod objects;
mod openings;
mod painting;
