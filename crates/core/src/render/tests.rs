use std::collections::HashMap;

use super::*;
use crate::document::{
    AreaFill, BrushPath, BrushWidth, CellSet, Color, DocumentName, FloorGeometry, Layer, LayerId,
    LayerName, MAP_BACKGROUND_DEFAULT, MapDocument, ObjectRef, Opacity, OpeningSprite, Paint,
    Rotation, ShapeId, ShapeStroke, Softness, StrokeWidth, TextureId, TextureOffset, TextureRef,
    TextureScale,
};
use crate::geometry::{CellCoord, PixelsPerCell, ShapeGeometry, WorldPoint, WorldRect};
use crate::texture::png_of;

pub(super) const RED: Color = Color::rgb(200, 0, 0);
pub(super) const BLUE: Color = Color::rgb(0, 0, 200);
pub(super) const PPC: u32 = 20;

#[derive(Default)]
pub(super) struct FakeAssets {
    pub(super) textures: HashMap<TextureRef, Vec<u8>>,
    pub(super) images: HashMap<ObjectRef, Vec<u8>>,
    pub(super) sprites: HashMap<OpeningSprite, Vec<u8>>,
}

impl RenderAssets for FakeAssets {
    fn texture(&self, texture: &TextureRef) -> Option<&[u8]> {
        self.textures.get(texture).map(Vec::as_slice)
    }

    fn object(&self, object: &ObjectRef) -> Option<&[u8]> {
        self.images.get(object).map(Vec::as_slice)
    }

    fn opening_sprite(&self, sprite: OpeningSprite) -> Option<&[u8]> {
        self.sprites.get(&sprite).map(Vec::as_slice)
    }
}

pub(super) fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).unwrap()
}

fn id(number: u128) -> ShapeId {
    ShapeId::from_uuid(uuid::Uuid::from_u128(number))
}

pub(super) fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> ShapeGeometry {
    ShapeGeometry::rect(WorldRect::from_corners(point(x0, y0), point(x1, y1))).unwrap()
}

pub(super) fn filled(number: u128, shape: ShapeGeometry, color: Color) -> AreaFill {
    AreaFill::new(id(number), shape, Some(Paint::Solid(color)), None)
}

fn brush(points: &[(f32, f32)], width: f32, softness: f32) -> BrushPath {
    let points = points.iter().map(|&(x, y)| point(x, y)).collect();
    let width = BrushWidth::new(width).unwrap();
    BrushPath::new(points, width, Softness::new(softness).unwrap()).unwrap()
}

fn map_with(items: Vec<AreaFill>) -> MapDocument {
    let mut map = MapDocument::new(DocumentName::new("Cripta").unwrap());
    let floor = map.layer_mut(LayerId::FIRST).unwrap();
    floor.shapes_mut().extend(items);
    map
}

/// Área de `columns × rows` células a partir da célula `corner`.
pub(super) struct Scene {
    pub(super) map: MapDocument,
    pub(super) assets: FakeAssets,
    pub(super) layers: Vec<LayerId>,
    pub(super) grid: bool,
    pub(super) lighting: bool,
    pub(super) corner: (i32, i32),
    pub(super) cells: (u32, u32),
}

impl Scene {
    pub(super) fn of(items: Vec<AreaFill>) -> Self {
        Self {
            map: map_with(items),
            assets: FakeAssets::default(),
            layers: vec![LayerId::FIRST],
            grid: false,
            lighting: false,
            corner: (0, 0),
            cells: (5, 5),
        }
    }

    pub(super) fn view(&self) -> RenderView<'_> {
        let corner = CellCoord::new(self.corner.0, self.corner.1);
        RenderView {
            document: &self.map,
            area: ExportArea::new(corner, self.cells.0, self.cells.1).unwrap(),
            pixels_per_cell: PixelsPerCell::new(f32::from(u16::try_from(PPC).unwrap())).unwrap(),
            layers: &self.layers,
            unstamped: &[],
            grid: self.grid,
            lighting: self.lighting,
        }
    }

    pub(super) fn tile(&self, rect: TileRect) -> Tile {
        let mut cache = AssetCache::new(&self.assets);
        render_tile(&self.view(), &mut cache, rect).unwrap()
    }

    pub(super) fn whole(&self) -> Tile {
        self.tile(TileRect {
            x: 0,
            y: 0,
            width: self.cells.0 * PPC,
            height: self.cells.1 * PPC,
        })
    }
}

pub(super) fn pixel(tile: &Tile, x: u32, y: u32) -> [u8; 4] {
    let at = usize::try_from((y * tile.width() + x) * 4).unwrap();
    tile.rgba()[at..at + 4].try_into().unwrap()
}

pub(super) fn opaque(color: Color) -> [u8; 4] {
    [color.red(), color.green(), color.blue(), 255]
}

#[test]
fn empty_map_is_the_background_color_everywhere() {
    let tile = Scene::of(vec![]).whole();
    assert_eq!((tile.width(), tile.height()), (100, 100));
    let background = opaque(MAP_BACKGROUND_DEFAULT);
    assert!(tile.rgba().chunks(4).all(|found| found == background));
}

#[test]
fn rectangle_covers_its_inside_and_does_not_pass_the_border() {
    let tile = Scene::of(vec![filled(1, rect(1.0, 1.0, 3.0, 2.0), RED)]).whole();
    for (x, y) in [(20, 20), (40, 30), (59, 39)] {
        assert_eq!(pixel(&tile, x, y), opaque(RED), "inside ({x}, {y})");
    }
    for (x, y) in [(19, 30), (60, 30), (40, 19), (40, 40)] {
        let found = pixel(&tile, x, y);
        assert_eq!(found, opaque(MAP_BACKGROUND_DEFAULT), "outside ({x}, {y})");
    }
}

#[test]
fn pentagram_leaves_its_middle_empty() {
    let points = [
        point(2.5, 0.5),
        point(3.7, 4.2),
        point(0.5, 1.9),
        point(4.5, 1.9),
        point(1.3, 4.2),
    ];
    let star = ShapeGeometry::polygon(points.to_vec()).unwrap();
    let tile = Scene::of(vec![filled(1, star, RED)]).whole();
    assert_eq!(pixel(&tile, 50, 52), opaque(MAP_BACKGROUND_DEFAULT));
    assert_eq!(pixel(&tile, 50, 24), opaque(RED));
}

#[test]
fn outline_is_centred_on_the_edge_of_the_shape() {
    let stroke = ShapeStroke {
        paint: Paint::Solid(BLUE),
        width: StrokeWidth::new(0.2).unwrap(),
    };
    let shape = rect(1.0, 1.0, 3.0, 3.0);
    let item = AreaFill::new(id(1), shape, Some(Paint::Solid(RED)), Some(stroke));
    let tile = Scene::of(vec![item]).whole();
    assert_eq!(pixel(&tile, 18, 40), opaque(BLUE));
    assert_eq!(pixel(&tile, 21, 40), opaque(BLUE));
    assert_eq!(pixel(&tile, 23, 40), opaque(RED));
    assert_eq!(pixel(&tile, 16, 40), opaque(MAP_BACKGROUND_DEFAULT));
}

pub(super) fn checker() -> (TextureRef, Vec<u8>) {
    let texture = TextureRef::Builtin {
        id: TextureId::new("xadrez").unwrap(),
    };
    let (red, blue) = (opaque(RED), opaque(BLUE));
    (texture, png_of(2, &[red, blue, blue, red]))
}

fn textured(shape: ShapeGeometry, texture: TextureRef) -> AreaFill {
    let paint = Paint::Texture {
        texture,
        scale: TextureScale::new(2.0).unwrap(),
        fallback: Color::rgb(1, 2, 3),
        rotation: Rotation::default(),
        offset: TextureOffset::default(),
    };
    AreaFill::new(id(1), shape, Some(paint), None)
}

#[test]
fn texture_repeats_every_scale_cells_from_the_world_origin_even_below_zero() {
    let (texture, bytes) = checker();
    let mut scene = Scene::of(vec![textured(rect(-3.0, -3.0, 3.0, 3.0), texture.clone())]);
    scene.assets.textures.insert(texture, bytes);
    (scene.corner, scene.cells) = ((-3, -3), (6, 6));
    let tile = scene.whole();
    // Um ladrilho são 2 células (40 px); cada texel, 20 px. Centro do texel:
    // célula par/ímpar do mundo.
    for cell_y in 0..6_u32 {
        for cell_x in 0..6_u32 {
            let world_parity = (cell_x + cell_y) % 2;
            let expected = if world_parity == 0 { RED } else { BLUE };
            let [red, _, blue, _] = pixel(&tile, cell_x * PPC + 10, cell_y * PPC + 10);
            // O centro do pixel cai meio pixel depois do centro do texel.
            let close = red.abs_diff(expected.red()) <= 12 && blue.abs_diff(expected.blue()) <= 12;
            assert!(close, "cell ({cell_x}, {cell_y}): {red} {blue}");
        }
    }
}

#[test]
fn texture_bigger_than_its_tile_is_averaged_instead_of_skipping_texels() {
    let texture = TextureRef::Builtin {
        id: TextureId::new("listras").unwrap(),
    };
    let (white, black) = ([255, 255, 255, 255], [0, 0, 0, 255]);
    let columns = (0..160 * 160).map(|at| if at % 2 == 0 { white } else { black });
    let bytes = png_of(160, &columns.collect::<Vec<_>>());
    let mut scene = Scene::of(vec![textured(rect(0.0, 0.0, 2.0, 2.0), texture.clone())]);
    scene.assets.textures.insert(texture, bytes);
    let tile = scene.whole();
    for x in [3, 10, 21] {
        let [red, ..] = pixel(&tile, x, 10);
        assert!((120..=136).contains(&red), "x {x}: {red}");
    }
}

#[test]
fn missing_texture_is_drawn_with_the_fallback_color() {
    let (texture, _) = checker();
    let tile = Scene::of(vec![textured(rect(0.0, 0.0, 2.0, 2.0), texture)]).whole();
    assert_eq!(pixel(&tile, 10, 10), [1, 2, 3, 255]);
}

#[test]
fn unreadable_texture_is_drawn_with_the_fallback_color() {
    let (texture, _) = checker();
    let mut scene = Scene::of(vec![textured(rect(0.0, 0.0, 2.0, 2.0), texture.clone())]);
    scene.assets.textures.insert(texture, b"lixo".to_vec());
    assert_eq!(pixel(&scene.whole(), 10, 10), [1, 2, 3, 255]);
}

fn stroke_item(number: u128, path: BrushPath, color: Color) -> AreaFill {
    let geometry = FloorGeometry::Brush(path);
    AreaFill::new(id(number), geometry, Some(Paint::Solid(color)), None)
}

#[test]
fn brush_stroke_of_one_point_is_a_disc() {
    let dab = brush(&[(2.5, 2.5)], 2.0, 0.0);
    let tile = Scene::of(vec![stroke_item(1, dab, RED)]).whole();
    assert_eq!(pixel(&tile, 50, 50), opaque(RED));
    assert_eq!(pixel(&tile, 68, 50), opaque(RED));
    assert_eq!(pixel(&tile, 50, 32), opaque(RED));
    assert_eq!(pixel(&tile, 72, 50), opaque(MAP_BACKGROUND_DEFAULT));
    assert_eq!(pixel(&tile, 66, 66), opaque(MAP_BACKGROUND_DEFAULT));
}

#[test]
fn brush_stroke_has_round_caps_and_joins() {
    let line = brush(&[(1.0, 1.0), (4.0, 1.0), (4.0, 4.0)], 1.0, 0.0);
    let tile = Scene::of(vec![stroke_item(1, line, RED)]).whole();
    assert_eq!(pixel(&tile, 12, 20), opaque(RED));
    assert_eq!(pixel(&tile, 11, 11), opaque(MAP_BACKGROUND_DEFAULT));
    assert_eq!(pixel(&tile, 88, 11), opaque(MAP_BACKGROUND_DEFAULT));
}

#[test]
fn soft_stroke_fades_from_the_middle_to_nothing() {
    let soft = brush(&[(0.0, 2.5), (5.0, 2.5)], 4.0, 0.5);
    let tile = Scene::of(vec![stroke_item(1, soft, RED)]).whole();
    let background = pixel(&tile, 50, 2);
    let edge = pixel(&tile, 50, 20);
    assert_eq!(pixel(&tile, 50, 50), opaque(RED));
    assert_eq!(background, opaque(MAP_BACKGROUND_DEFAULT));
    assert!(RED.green() < edge[1] && edge[1] < background[1], "{edge:?}");
}

#[test]
fn neighbouring_cells_have_no_seam() {
    let cells = vec![CellCoord::new(0, 0), CellCoord::new(1, 0)];
    let patch = CellSet::new(cells).unwrap();
    let item = AreaFill::new(
        id(1),
        FloorGeometry::Cells(patch),
        Some(Paint::Solid(RED)),
        None,
    );
    let tile = Scene::of(vec![item]).whole();
    assert!((0..40).all(|x| pixel(&tile, x, 10) == opaque(RED)));
    assert_eq!(pixel(&tile, 40, 10), opaque(MAP_BACKGROUND_DEFAULT));
}

#[test]
fn eraser_opens_a_hole_without_erasing_the_item_below() {
    let below = filled(1, rect(0.0, 0.0, 5.0, 5.0), BLUE);
    let above = filled(2, rect(0.0, 0.0, 5.0, 5.0), RED).erased(brush(&[(2.5, 2.5)], 2.0, 0.0));
    let tile = Scene::of(vec![below, above]).whole();
    assert_eq!(pixel(&tile, 50, 50), opaque(BLUE));
    assert_eq!(pixel(&tile, 5, 5), opaque(RED));
}

#[test]
fn eraser_also_cuts_a_brush_stroke() {
    let line = brush(&[(0.0, 2.5), (5.0, 2.5)], 2.0, 0.0);
    let item = stroke_item(1, line, RED).erased(brush(&[(2.5, 2.5)], 1.0, 0.0));
    let tile = Scene::of(vec![item]).whole();
    assert_eq!(pixel(&tile, 50, 50), opaque(MAP_BACKGROUND_DEFAULT));
    assert_eq!(pixel(&tile, 10, 50), opaque(RED));
}

#[test]
fn half_opaque_layer_is_composed_as_a_group() {
    let items = vec![
        filled(1, rect(0.0, 0.0, 3.0, 3.0), RED),
        filled(2, rect(2.0, 0.0, 5.0, 3.0), RED),
    ];
    let mut scene = Scene::of(items);
    let floor = scene.map.layer_mut(LayerId::FIRST).unwrap();
    floor.set_opacity(Opacity::new(0.5).unwrap());
    let tile = scene.whole();
    assert_eq!(pixel(&tile, 50, 30), pixel(&tile, 10, 30));
    let [red, ..] = pixel(&tile, 10, 30);
    let half = u16::midpoint(RED.red().into(), MAP_BACKGROUND_DEFAULT.red().into());
    assert!(u16::from(red).abs_diff(half) <= 1, "{red}");
}

#[test]
fn layer_outside_the_list_does_not_show() {
    let mut scene = Scene::of(vec![filled(1, rect(0.0, 0.0, 5.0, 5.0), RED)]);
    scene.layers = vec![LayerId::SECOND];
    assert_eq!(
        pixel(&scene.whole(), 50, 50),
        opaque(MAP_BACKGROUND_DEFAULT)
    );
}

#[test]
fn hidden_layer_that_is_in_the_list_still_shows() {
    let mut scene = Scene::of(vec![filled(1, rect(0.0, 0.0, 5.0, 5.0), RED)]);
    let floor = scene.map.layer_mut(LayerId::FIRST).unwrap();
    floor.set_visible(false);
    assert_eq!(pixel(&scene.whole(), 50, 50), opaque(RED));
}

#[test]
fn floor_layers_are_drawn_in_the_document_order() {
    let mut scene = Scene::of(vec![filled(1, rect(0.0, 0.0, 5.0, 5.0), RED)]);
    let upper = LayerId::from_uuid(uuid::Uuid::from_u128(99));
    let mut layer = Layer::floor(upper, LayerName::new("Tapete").unwrap());
    layer
        .shapes_mut()
        .push(filled(2, rect(0.0, 0.0, 5.0, 5.0), BLUE));
    scene.map.layers_mut().push(layer);
    scene.layers.push(upper);
    assert_eq!(pixel(&scene.whole(), 50, 50), opaque(BLUE));
}

fn busy_items(texture: TextureRef) -> Vec<AreaFill> {
    let stroke = ShapeStroke {
        paint: Paint::Solid(BLUE),
        width: StrokeWidth::new(0.3).unwrap(),
    };
    let ellipse = ShapeGeometry::ellipse(point(3.3, 3.1), 2.9, 2.2).unwrap();
    let outlined = AreaFill::new(id(2), ellipse, Some(Paint::Solid(RED)), Some(stroke));
    let triangle = vec![point(0.2, 7.7), point(7.9, 6.1), point(4.4, 1.3)];
    vec![
        textured(rect(0.35, 0.65, 7.15, 7.45), texture),
        outlined,
        filled(3, ShapeGeometry::polygon(triangle).unwrap(), BLUE),
        stroke_item(
            4,
            brush(&[(0.5, 0.5), (4.1, 3.3), (7.5, 2.2)], 2.6, 1.0),
            RED,
        )
        .erased(brush(&[(2.0, 0.0), (3.2, 6.0)], 1.1, 0.7)),
    ]
}

/// Um pouco de tudo, com borda suave e contornos atravessando as emendas.
fn busy_scene() -> Scene {
    let (texture, bytes) = checker();
    let mut scene = Scene::of(busy_items(texture.clone()));
    scene.assets.textures.insert(texture, bytes);
    let floor = scene.map.layer_mut(LayerId::FIRST).unwrap();
    floor.set_opacity(Opacity::new(0.8).unwrap());
    scene.cells = (8, 8);
    scene
}

/// Os pixels de `part`, comparados com os mesmos pixels de `whole`.
pub(super) fn assert_same_pixels(whole: &Tile, part: &Tile, corner: (u32, u32)) {
    let positions = (0..part.height()).flat_map(|y| (0..part.width()).map(move |x| (x, y)));
    for (x, y) in positions {
        let at = (corner.0 + x, corner.1 + y);
        assert_eq!(pixel(part, x, y), pixel(whole, at.0, at.1), "at {at:?}");
    }
}

#[test]
fn image_assembled_from_64_px_tiles_is_identical_to_the_whole_one() {
    let scene = busy_scene();
    let whole = scene.whole();
    let side = scene.cells.0 * PPC;
    let starts = (0..side).step_by(64);
    let corners = starts
        .clone()
        .flat_map(|top| starts.clone().map(move |left| (left, top)));
    for (left, top) in corners {
        let part = scene.tile(TileRect {
            x: left,
            y: top,
            width: 64.min(side - left),
            height: 64.min(side - top),
        });
        assert_same_pixels(&whole, &part, (left, top));
    }
}

#[test]
fn tile_without_pixels_is_refused_citing_the_size() {
    let view_map = map_with(vec![]);
    let assets = FakeAssets::default();
    let view = RenderView {
        document: &view_map,
        area: ExportArea::new(CellCoord::new(0, 0), 1, 1).unwrap(),
        pixels_per_cell: PixelsPerCell::DEFAULT,
        layers: &[],
        unstamped: &[],
        grid: false,
        lighting: false,
    };
    let rect = TileRect {
        x: 0,
        y: 0,
        width: 0,
        height: 8,
    };
    let refused = render_tile(&view, &mut AssetCache::new(&assets), rect).unwrap_err();
    assert_eq!(refused, RenderError::TileSize { rect });
    assert!(refused.to_string().contains("0 × 8"), "{refused}");
}
