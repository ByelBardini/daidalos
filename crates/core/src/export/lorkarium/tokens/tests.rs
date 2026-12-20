use std::io::Cursor;

use image::{ImageFormat as FileFormat, Rgba, RgbaImage};
use serde_json::{Value, json};
use uuid::Uuid;

use super::*;
use crate::document::{AreaFill, Color, DocumentName, ObjectAssetId, ObjectId, Paint, ShapeId};
use crate::export::{
    AreaChoice, ExportOptions, ExportProgress, ExportReport, Flow, ImageFormat, export_lorkarium,
};
use crate::geometry::{ShapeGeometry, WorldPoint, WorldRect};
use crate::render::RenderAssets;

/// Um quadrado vermelho para o `barril`; os outros não têm imagem.
struct Barrel(Vec<u8>);

impl Barrel {
    fn new() -> Self {
        let mut png = Cursor::new(Vec::new());
        let red = RgbaImage::from_pixel(4, 4, Rgba([220, 0, 0, 255]));
        red.write_to(&mut png, FileFormat::Png).unwrap();
        Self(png.into_inner())
    }
}

impl RenderAssets for Barrel {
    fn texture(&self, _: &crate::document::TextureRef) -> Option<&[u8]> {
        None
    }

    fn object(&self, asset: &ObjectRef) -> Option<&[u8]> {
        (*asset == builtin("barril")).then_some(self.0.as_slice())
    }
}

struct Silent;

impl ExportProgress for Silent {
    fn report(&mut self, _: u8) -> Flow {
        Flow::Continue
    }
}

fn builtin(name: &str) -> ObjectRef {
    ObjectRef::Builtin {
        id: ObjectAssetId::new(name).unwrap(),
    }
}

fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).unwrap()
}

/// Um chão de 0 a 10: a área exportada vai de −1 a 11, 12 casas por lado.
fn floored() -> MapDocument {
    let mut map = MapDocument::new(DocumentName::new("Cripta").unwrap());
    let corners = WorldRect::from_corners(point(0.0, 0.0), point(10.0, 10.0));
    let floor = AreaFill::new(
        ShapeId::from_uuid(Uuid::from_u128(1)),
        ShapeGeometry::rect(corners).unwrap(),
        Some(Paint::Solid(Color::rgb(200, 190, 170))),
        None,
    );
    let layer = map.layer_mut(LayerId::FIRST).unwrap();
    layer.shapes_mut().push(floor);
    map
}

fn object(asset: &str, at: (f32, f32), size: (f32, f32), degrees: f32) -> PlacedObject {
    PlacedObject {
        id: ObjectId::from_uuid(Uuid::from_u128(2)),
        asset: builtin(asset),
        position: point(at.0, at.1),
        size: ObjectSize::new(size.0, size.1).unwrap(),
        rotation: Rotation::new(degrees).unwrap(),
        scale: ObjectScale::DEFAULT,
        flip_x: false,
        flip_y: false,
        light: None,
        blocks_light: false,
        tint: None,
        group: None,
    }
}

fn with_objects(objects: Vec<PlacedObject>) -> MapDocument {
    let mut map = floored();
    let layer = map.layer_mut(LayerId::THIRD).unwrap();
    layer.objects_mut().unwrap().extend(objects);
    map
}

fn options(token_layers: Vec<LayerId>) -> ExportOptions {
    ExportOptions {
        format: ImageFormat::Png,
        pixels_per_cell: PixelsPerCell::new(20.0).unwrap(),
        layers: vec![LayerId::FIRST, LayerId::THIRD],
        token_layers,
        grid: true,
        lighting: true,
        area: AreaChoice::Content,
    }
}

fn exported(map: &MapDocument, token_layers: Vec<LayerId>) -> (Value, ExportReport) {
    let mut file = Vec::new();
    let options = options(token_layers);
    let report = export_lorkarium(map, &options, &Barrel::new(), &mut Silent, &mut file).unwrap();
    (serde_json::from_slice(&file).unwrap(), report)
}

fn decoded(data: &Value) -> RgbaImage {
    let webp = STANDARD.decode(data.as_str().unwrap()).unwrap();
    image::load_from_memory(&webp).unwrap().into_rgba8()
}

/// O ponto do mundo `(3,5; 3,5)` no fundo, a 20 px por casa.
fn background_pixel(file: &Value) -> [u8; 4] {
    decoded(&file["background"]["data"]).get_pixel(90, 90).0
}

#[test]
fn object_of_a_token_layer_leaves_the_background_and_becomes_a_token() {
    let map = with_objects(vec![object("barril", (3.5, 3.5), (1.0, 1.0), 0.0)]);
    let (file, report) = exported(&map, vec![LayerId::THIRD]);
    let expected = json!([{
        "name": "Objetos 1", "col": 4, "row": 4, "width": 1.0, "height": 1.0, "image": 0
    }]);
    assert_eq!(file["tokens"], expected);
    assert_eq!(report.missing_objects, 0);
    assert!(background_pixel(&file)[1] > 150, "floor shows");
    let sprite = decoded(&file["tokenImages"][0]["data"]);
    assert_eq!((sprite.width(), sprite.height()), (20, 20));
    assert!(sprite.get_pixel(10, 10).0[0] > 180);
}

#[test]
fn object_of_an_unmarked_layer_stays_drawn_and_makes_no_token() {
    let map = with_objects(vec![object("barril", (3.5, 3.5), (1.0, 1.0), 0.0)]);
    let (file, _) = exported(&map, Vec::new());
    assert_eq!(file["tokens"], json!([]));
    assert_eq!(file["tokenImages"], json!([]));
    assert!(background_pixel(&file)[1] < 60, "barrel is drawn");
}

#[test]
fn equal_looks_share_an_image_and_a_turned_one_gets_its_own_size() {
    let map = with_objects(vec![
        object("barril", (3.0, 3.0), (2.0, 1.0), 0.0),
        object("barril", (6.0, 6.0), (2.0, 1.0), 0.0),
        object("barril", (8.0, 3.0), (2.0, 1.0), 90.0),
    ]);
    let (file, _) = exported(&map, vec![LayerId::THIRD]);
    let images: Vec<_> = file["tokens"]
        .as_array()
        .unwrap()
        .iter()
        .map(|token| token["image"].clone())
        .collect();
    assert_eq!(images, [json!(0), json!(0), json!(1)]);
    let turned = &file["tokens"][2];
    assert_eq!(
        (&turned["width"], &turned["height"]),
        (&json!(1.0), &json!(2.0))
    );
}

#[test]
fn object_without_image_makes_no_token_and_is_counted() {
    let map = with_objects(vec![object("sumido", (3.0, 3.0), (1.0, 1.0), 0.0)]);
    let (file, report) = exported(&map, vec![LayerId::THIRD]);
    assert_eq!(file["tokens"], json!([]));
    assert_eq!(report.missing_objects, 1);
}

#[test]
fn token_side_covers_the_object_in_half_cells_within_the_ceiling() {
    assert_eq!(halves(1.0, 100), 2);
    assert_eq!(halves(1.2, 100), 3);
    assert_eq!(halves(0.1, 100), 1);
    assert_eq!(halves(30.0, 100), 20);
    assert_eq!(halves(30.0, 4), 8);
}

#[test]
fn token_cell_is_the_nearest_one_and_stays_in_the_grid() {
    assert_eq!(corner(3.4, 2, 10), 3);
    assert_eq!(corner(3.6, 2, 10), 3);
    assert_eq!(corner(4.2, 2, 10), 4);
    assert_eq!(corner(0.0, 4, 10), 0);
    assert_eq!(corner(10.0, 4, 10), 8);
}

#[test]
fn more_than_500_tokens_or_100_images_are_refused_citing_the_count() {
    let crowd = vec![object("barril", (3.0, 3.0), (1.0, 1.0), 0.0); 501];
    let looks = (0..101_u8)
        .map(|turn| object("barril", (3.0, 3.0), (1.0, 1.0), f32::from(turn)))
        .collect();
    for (objects, message) in [
        (crowd, "lorkarium map must have <= 500 tokens, got 501"),
        (
            looks,
            "lorkarium map must have <= 100 token images, got 101",
        ),
    ] {
        let map = with_objects(objects);
        let options = options(vec![LayerId::THIRD]);
        let refused = crate::export::lorkarium_summary(&map, &options).unwrap_err();
        assert_eq!(refused.to_string(), message);
    }
}
