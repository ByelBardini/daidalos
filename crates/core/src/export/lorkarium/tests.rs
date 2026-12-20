use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use uuid::Uuid;

use super::*;
use crate::document::{
    AreaEffect, AreaFill, AreaId, Color, Darkness, DocumentName, LayerId, LightArea, LightId,
    LightRadius, LightSoftness, LightSource, LightingSettings, ObjectAssetId, ObjectId, ObjectRef,
    ObjectScale, ObjectSize, Opacity, Paint, PlacedObject, PointLight, Rotation, ShapeId,
    TextureRef, Wall, WallId, WallThickness,
};
use crate::export::{AreaChoice, Flow, ImageFormat};
use crate::geometry::{ShapeGeometry, WorldPoint, WorldRect};

struct NoImages;

impl RenderAssets for NoImages {
    fn texture(&self, _: &TextureRef) -> Option<&[u8]> {
        None
    }

    fn object(&self, _: &ObjectRef) -> Option<&[u8]> {
        None
    }
}

/// Responde sempre o mesmo e guarda o último andamento.
struct Answering(Flow, u8);

impl ExportProgress for Answering {
    fn report(&mut self, percent: u8) -> Flow {
        self.1 = percent;
        self.0
    }
}

fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).unwrap()
}

fn rect(width: f32, height: f32) -> ShapeGeometry {
    let corners = WorldRect::from_corners(point(0.0, 0.0), point(width, height));
    ShapeGeometry::rect(corners).unwrap()
}

/// Um chão claro que, com a borda de 1 casa, dá `width + 2` por `height + 2`.
fn floored(width: f32, height: f32) -> MapDocument {
    let mut map = MapDocument::new(DocumentName::new("Cripta").unwrap());
    let paint = Paint::Solid(Color::rgb(200, 190, 170));
    let id = ShapeId::from_uuid(Uuid::from_u128(1));
    let floor = AreaFill::new(id, rect(width, height), Some(paint), None);
    map.layer_mut(LayerId::FIRST)
        .unwrap()
        .shapes_mut()
        .push(floor);
    map
}

fn options(pixels: f32) -> ExportOptions {
    ExportOptions {
        format: ImageFormat::Png,
        pixels_per_cell: PixelsPerCell::new(pixels).unwrap(),
        layers: vec![
            LayerId::FIRST,
            LayerId::SECOND,
            LayerId::THIRD,
            LayerId::FOURTH,
        ],
        grid: true,
        lighting: true,
        token_layers: Vec::new(),
        area: AreaChoice::Content,
    }
}

fn source() -> LightSource {
    LightSource {
        color: Color::rgb(0xff, 0xd9, 0xa0),
        radius: LightRadius::new(4.0).unwrap(),
        softness: LightSoftness::new(0.5).unwrap(),
        ..LightSource::DEFAULT
    }
}

fn add_light(map: &mut MapDocument, n: u128, at: (f32, f32)) {
    let light = PointLight {
        id: LightId::from_uuid(Uuid::from_u128(n)),
        position: point(at.0, at.1),
        source: source(),
    };
    let layer = map.layer_mut(LayerId::FOURTH).unwrap();
    layer.lights_mut().unwrap().push(light);
}

fn add_lit_object(map: &mut MapDocument, at: (f32, f32)) {
    let object = PlacedObject {
        id: ObjectId::from_uuid(Uuid::from_u128(3)),
        asset: ObjectRef::Builtin {
            id: ObjectAssetId::new("tocha").unwrap(),
        },
        position: point(at.0, at.1),
        size: ObjectSize::new(1.0, 1.0).unwrap(),
        rotation: Rotation::new(0.0).unwrap(),
        scale: ObjectScale::DEFAULT,
        flip_x: false,
        flip_y: false,
        light: Some(source()),
        blocks_light: false,
        tint: None,
        group: None,
    };
    let layer = map.layer_mut(LayerId::THIRD).unwrap();
    layer.objects_mut().unwrap().push(object);
}

fn add_area(map: &mut MapDocument, n: u128, effect: AreaEffect) {
    let area = LightArea {
        id: AreaId::from_uuid(Uuid::from_u128(n)),
        geometry: rect(2.0, 2.0),
        effect,
    };
    let layer = map.layer_mut(LayerId::FOURTH).unwrap();
    layer.areas_mut().unwrap().push(area);
}

/// `count` paredes curtas de `points` pontos dentro de um chão de 10 × 10.
fn add_walls(map: &mut MapDocument, count: u16, points: u16) {
    for n in 0..count {
        let path = (0..points)
            .map(|step| point(f32::from(step) * 0.02, f32::from(step % 2) + 1.0))
            .collect();
        let paint = Paint::Solid(Color::rgb(0, 0, 0));
        let id = WallId::from_uuid(Uuid::from_u128(1000 + u128::from(n)));
        let thickness = WallThickness::DEFAULT;
        let wall = Wall::new(id, path, false, thickness, paint, Vec::new()).unwrap();
        let layer = map.layer_mut(LayerId::SECOND).unwrap();
        layer.walls_mut().unwrap().push(wall);
    }
}

fn summary(map: &MapDocument) -> Result<LorkariumSummary, LorkariumError> {
    lorkarium_summary(map, &options(100.0))
}

fn exported(map: &MapDocument, chosen: &ExportOptions) -> Value {
    let mut file = Vec::new();
    let mut progress = Answering(Flow::Continue, 0);
    export_lorkarium(map, chosen, &NoImages, &mut progress, &mut file).unwrap();
    assert_eq!(progress.1, 100);
    serde_json::from_slice(&file).unwrap()
}

#[test]
fn light_of_radius_4_and_half_softness_is_2_bright_and_2_dim() {
    let mut map = floored(10.0, 6.0);
    add_light(&mut map, 4, (5.0, 3.0));
    let file = exported(&map, &options(10.0));
    let expected = json!([{ "x": 6.0, "y": 4.0, "bright": 2.0, "dim": 2.0, "color": "#ffd9a0" }]);
    assert_eq!(file["lights"], expected);
}

#[test]
fn lit_object_is_a_light_at_its_center() {
    let mut map = floored(10.0, 6.0);
    add_lit_object(&mut map, (2.0, 3.0));
    let file = exported(&map, &options(10.0));
    assert_eq!(file["lights"][0]["x"], json!(3.0));
    assert_eq!(file["lights"][0]["y"], json!(4.0));
}

#[test]
fn light_outside_the_area_stays_out() {
    let mut map = floored(10.0, 6.0);
    add_light(&mut map, 4, (50.0, 3.0));
    assert_eq!(summary(&map).unwrap().lights, 0);
}

#[test]
fn lighting_layer_left_out_or_at_zero_opacity_sends_no_light() {
    let mut map = floored(10.0, 6.0);
    add_light(&mut map, 4, (5.0, 3.0));
    let mut chosen = options(100.0);
    chosen.layers = vec![LayerId::FIRST];
    assert_eq!(lorkarium_summary(&map, &chosen).unwrap().lights, 0);
    let layer = map.layer_mut(LayerId::FOURTH).unwrap();
    layer.set_opacity(Opacity::new(0.0).unwrap());
    assert_eq!(summary(&map).unwrap().lights, 0);
}

#[test]
fn light_areas_and_magic_darkness_are_only_counted() {
    let mut map = floored(10.0, 6.0);
    add_area(&mut map, 5, AreaEffect::MagicDarkness);
    add_area(&mut map, 6, AreaEffect::Light(source()));
    add_area(&mut map, 7, AreaEffect::Light(source()));
    let found = summary(&map).unwrap();
    assert_eq!(
        (found.light_areas, found.magic_darkness, found.lights),
        (2, 1, 0)
    );
}

#[test]
fn vision_follows_the_darkness_of_the_map() {
    let mut map = floored(2.0, 2.0);
    assert_eq!(exported(&map, &options(10.0))["vision"], json!("daylight"));
    let mut settings = LightingSettings {
        enabled: true,
        ..LightingSettings::default()
    };
    settings.ambient.darkness = Darkness::new(1.0).unwrap();
    map.set_lighting(settings);
    assert_eq!(exported(&map, &options(10.0))["vision"], json!("dark"));
}

#[test]
fn grid_goes_with_its_cells_opacity_and_the_chosen_visibility() {
    let map = floored(2.0, 2.0);
    let shown = json!({ "widthCells": 4, "heightCells": 4, "visible": true, "opacity": 25 });
    assert_eq!(exported(&map, &options(10.0))["grid"], shown);
    let mut hidden = options(10.0);
    hidden.grid = false;
    assert_eq!(exported(&map, &hidden)["grid"]["visible"], json!(false));
}

#[test]
fn requested_pixels_are_kept_while_the_side_fits_in_4096() {
    let found = summary(&floored(28.0, 18.0)).unwrap();
    assert_eq!((found.columns, found.rows), (30, 20));
    assert_eq!((found.size.width, found.size.height), (3000, 2000));
}

#[test]
fn pixels_are_reduced_until_the_longest_side_is_4096() {
    let found = lorkarium_summary(&floored(32.0, 20.0), &options(200.0)).unwrap();
    assert_eq!((found.size.width, found.size.height), (4096, 2650));
    assert!(found.pixels_per_cell.get() < 121.0);
}

#[test]
fn grid_of_101_cells_is_refused_and_100_passes() {
    assert!(summary(&floored(98.0, 1.0)).is_ok());
    let message = summary(&floored(99.0, 1.0)).unwrap_err().to_string();
    assert_eq!(
        message,
        "lorkarium grid must be 1..=100 by 1..=100 cells, got 101 × 3"
    );
}

#[test]
fn wall_501_is_refused_and_500_passes() {
    let mut map = floored(10.0, 10.0);
    add_walls(&mut map, 500, 2);
    assert_eq!(summary(&map).unwrap().walls, 500);
    add_walls_after(&mut map);
    assert!(matches!(
        summary(&map),
        Err(LorkariumError::TooManyWalls { walls: 501 })
    ));
}

fn add_walls_after(map: &mut MapDocument) {
    let path = vec![point(1.0, 1.0), point(2.0, 1.0)];
    let paint = Paint::Solid(Color::rgb(0, 0, 0));
    let id = WallId::from_uuid(Uuid::from_u128(9999));
    let wall = Wall::new(id, path, false, WallThickness::DEFAULT, paint, Vec::new()).unwrap();
    let layer = map.layer_mut(LayerId::SECOND).unwrap();
    layer.walls_mut().unwrap().push(wall);
}

#[test]
fn segment_4001_is_refused_and_4000_passes() {
    let mut map = floored(10.0, 10.0);
    add_walls(&mut map, 10, 401);
    assert!(summary(&map).is_ok());
    add_walls_after(&mut map);
    assert!(matches!(
        summary(&map),
        Err(LorkariumError::TooManySegments { segments: 4001 })
    ));
}

#[test]
fn light_101_is_refused_and_100_passes() {
    let mut map = floored(10.0, 10.0);
    for n in 0..100 {
        add_light(&mut map, 100 + n, (5.0, 5.0));
    }
    assert_eq!(summary(&map).unwrap().lights, 100);
    add_light(&mut map, 500, (5.0, 5.0));
    assert!(matches!(
        summary(&map),
        Err(LorkariumError::TooManyLights { lights: 101 })
    ));
}

#[test]
fn empty_map_is_refused_with_the_region_error() {
    let map = MapDocument::new(DocumentName::new("Vazio").unwrap());
    assert!(matches!(
        summary(&map),
        Err(LorkariumError::Region(RegionError::Empty))
    ));
}

#[test]
fn cancelling_writes_nothing() {
    let map = floored(2.0, 2.0);
    let mut file = Vec::new();
    let mut progress = Answering(Flow::Cancel, 0);
    let refused = export_lorkarium(&map, &options(10.0), &NoImages, &mut progress, &mut file);
    assert!(matches!(
        refused,
        Err(LorkariumError::Export(ExportError::Cancelled))
    ));
    assert_eq!(file, Vec::<u8>::new());
}

/// Dois pontos do fundo de um chão 2 × 2 a 20 px por célula: um sobre a linha
/// do grid e um no miolo.
fn floor_pixels(darkness: bool) -> [[u8; 3]; 2] {
    let mut map = floored(2.0, 2.0);
    map.set_lighting(LightingSettings {
        enabled: darkness,
        ..LightingSettings::default()
    });
    let file = exported(&map, &options(20.0));
    let data = file["background"]["data"].as_str().unwrap();
    let webp = STANDARD.decode(data).unwrap();
    let picture = image::load_from_memory(&webp).unwrap().to_rgb8();
    assert_eq!((picture.width(), picture.height()), (80, 80));
    [(40, 40), (30, 30)].map(|(x, y)| picture.get_pixel(x, y).0)
}

#[test]
fn background_has_no_grid() {
    for [red, green, blue] in floor_pixels(false) {
        let near = |value: u8, wanted: u8| value.abs_diff(wanted) <= 6;
        assert!(
            near(red, 200) && near(green, 190) && near(blue, 170),
            "{red} {green} {blue}"
        );
    }
}

#[test]
fn background_carries_the_darkness_of_the_map() {
    for [red, green, blue] in floor_pixels(true) {
        assert!(red < 120 && green < 120, "{red} {green} {blue}");
    }
}
