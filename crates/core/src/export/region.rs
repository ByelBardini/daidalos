use thiserror::Error;

use super::options::{AreaChoice, ExportOptions};
use crate::document::{
    AreaFill, ExportArea, ExportAreaError, FloorGeometry, Layer, LayerId, MapDocument, Wall,
};
use crate::geometry::{CellCoord, WorldError, WorldRect, opening_layout};

/// Até onde o desfoque de um traço é visível, em desvios da curva; o mesmo do
/// desenho do editor.
pub(crate) const BLUR_REACH: f32 = 3.0;
/// Células de folga em volta do desenho, de cada lado.
const BORDER: u32 = 1;

/// Por que não há o que recortar.
///
/// # Examples
///
/// ```
/// use daidalos_core::export::RegionError;
///
/// let refused = RegionError::TooLarge { columns: 1002, rows: 3 };
/// assert!(refused.to_string().contains("1002 × 3"));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Error)]
pub enum RegionError {
    /// As camadas escolhidas não têm desenho.
    #[error("nothing to export: the chosen layers must have at least one drawing, got 0")]
    Empty,
    /// Pediram a área marcada e o mapa não tem uma.
    #[error("export area must be marked on the map to export it, got none")]
    NoMarkedArea,
    /// O desenho, com a borda, passa da maior área.
    #[error("drawing must fit 1..=1000 columns and rows, got {columns} × {rows}")]
    TooLarge {
        /// Colunas que o desenho pede, com a borda.
        columns: u32,
        /// Linhas que o desenho pede, com a borda.
        rows: u32,
    },
    /// O desenho passa do alcance das células.
    #[error(transparent)]
    OutOfCellRange(#[from] WorldError),
}

/// O pedaço do mundo que vira imagem: a área marcada, ou a caixa do desenho das
/// camadas escolhidas crescida até células inteiras, mais 1 célula de borda.
/// Luzes e áreas de luz não ampliam a caixa.
///
/// # Errors
///
/// [`RegionError`] sem desenho, sem área marcada ou com desenho grande demais.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{DocumentName, LayerId, MapDocument};
/// use daidalos_core::export::{AreaChoice, ExportOptions, ImageFormat, RegionError, export_region};
/// use daidalos_core::geometry::PixelsPerCell;
///
/// let map = MapDocument::new(DocumentName::new("Taverna")?);
/// let options = ExportOptions {
///     format: ImageFormat::Png,
///     pixels_per_cell: PixelsPerCell::DEFAULT,
///     layers: vec![LayerId::FIRST],
///     grid: true,
///     lighting: true,
///     token_layers: Vec::new(),
///     area: AreaChoice::Content,
/// };
/// assert_eq!(export_region(&map, &options), Err(RegionError::Empty));
/// # Ok::<(), daidalos_core::document::DocumentNameError>(())
/// ```
pub fn export_region(
    map: &MapDocument,
    options: &ExportOptions,
) -> Result<ExportArea, RegionError> {
    match options.area {
        AreaChoice::Marked => map.export_area().ok_or(RegionError::NoMarkedArea),
        AreaChoice::Content => {
            let drawn = drawn_bounds(map, &options.layers)?.ok_or(RegionError::Empty)?;
            bordered(drawn)
        }
    }
}

fn drawn_bounds(map: &MapDocument, chosen: &[LayerId]) -> Result<Option<WorldRect>, WorldError> {
    let layers = map.layers().iter();
    layers
        .filter(|layer| chosen.contains(&layer.id()))
        .flat_map(layer_boxes)
        .try_fold(None, |all: Option<WorldRect>, next| {
            let next = next?;
            Ok(Some(all.map_or(next, |all| all.union(next))))
        })
}

/// Só o que sai na imagem: Chão, paredes e objetos, sem luzes nem áreas.
fn layer_boxes(layer: &Layer) -> impl Iterator<Item = Result<WorldRect, WorldError>> + '_ {
    let floor = layer.shapes().iter().map(floor_box);
    let walls = layer.walls().iter().filter_map(wall_box);
    let objects = layer.objects().iter().map(|object| Ok(object.bounds()));
    floor.chain(walls).chain(objects)
}

fn floor_box(item: &AreaFill) -> Result<WorldRect, WorldError> {
    let outline = item.stroke().map_or(0.0, |stroke| stroke.width.get() / 2.0);
    grown(item.bounds(), outline.max(blur_overflow(item.geometry())))
}

/// Quanto o desfoque passa da largura do traço, em células.
fn blur_overflow(geometry: &FloorGeometry) -> f32 {
    let FloorGeometry::Brush(path) = geometry else {
        return 0.0;
    };
    let edge = path.softness().edge(path.width());
    let reach = edge.core_width / 2.0 + BLUR_REACH * edge.deviation;
    (reach - path.width().get() / 2.0).max(0.0)
}

fn wall_box(wall: &Wall) -> Option<Result<WorldRect, WorldError>> {
    let points = wall.points().iter();
    let axis = points
        .map(|&at| WorldRect::from_corners(at, at))
        .reduce(WorldRect::union)?;
    let body = grown(axis, wall.thickness().get() / 2.0);
    // A folha aberta sai da parede.
    let openings = wall.openings().iter();
    let drawn = openings.filter_map(|opening| opening_layout(wall, opening));
    Some(body.map(|body| drawn.fold(body, |all, layout| all.union(layout.bounds))))
}

fn grown(rect: WorldRect, margin: f32) -> Result<WorldRect, WorldError> {
    let min = rect.min().offset(-margin, -margin)?;
    let max = rect.max().offset(margin, margin)?;
    Ok(WorldRect::from_corners(min, max))
}

fn bordered(drawn: WorldRect) -> Result<ExportArea, RegionError> {
    let both = BORDER * 2;
    let covered = ExportArea::covering(drawn).map_err(|error| refusal(error, both))?;
    let corner = covered.origin();
    let origin = CellCoord::new(
        corner.x().saturating_sub_unsigned(BORDER),
        corner.y().saturating_sub_unsigned(BORDER),
    );
    let columns = covered.columns().saturating_add(both);
    let rows = covered.rows().saturating_add(both);
    ExportArea::new(origin, columns, rows).map_err(|error| refusal(error, 0))
}

/// `missing_border` é a borda que as células recusadas ainda não contam.
fn refusal(error: ExportAreaError, missing_border: u32) -> RegionError {
    match error {
        ExportAreaError::SizeOutOfRange { columns, rows } => RegionError::TooLarge {
            columns: columns.saturating_add(missing_border),
            rows: rows.saturating_add(missing_border),
        },
        ExportAreaError::OutOfCellRange(world) => RegionError::OutOfCellRange(world),
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;
    use crate::document::{
        AreaEffect, AreaFill, AreaId, BrushPath, BrushWidth, Color, DocumentName, FloorGeometry,
        LayerId, LightArea, LightId, LightSource, Note, NoteIcon, NoteId, NoteText, ObjectAssetId,
        ObjectId, ObjectRef, ObjectScale, ObjectSize, Opening, OpeningId, OpeningKind,
        OpeningSprite, OpeningWidth, Paint, PlacedObject, PointLight, Rotation, SegmentFraction,
        ShapeId, ShapeStroke, Softness, StrokeWidth, Wall, WallId, WallThickness,
    };
    use crate::export::{AreaChoice, ImageFormat, ImageSize};
    use crate::geometry::{CellCoord, PixelsPerCell, ShapeGeometry, WorldPoint, WorldRect};

    fn point(x: f32, y: f32) -> WorldPoint {
        WorldPoint::new(x, y).unwrap()
    }

    fn area(x: i32, y: i32, columns: u32, rows: u32) -> ExportArea {
        ExportArea::new(CellCoord::new(x, y), columns, rows).unwrap()
    }

    fn black() -> Paint {
        Paint::Solid(Color::rgb(0, 0, 0))
    }

    fn room(min: (f32, f32), max: (f32, f32)) -> AreaFill {
        let rect = WorldRect::from_corners(point(min.0, min.1), point(max.0, max.1));
        let id = ShapeId::from_uuid(Uuid::from_u128(1));
        AreaFill::new(id, ShapeGeometry::rect(rect).unwrap(), Some(black()), None)
    }

    fn map_with_floor(shapes: Vec<AreaFill>) -> MapDocument {
        let mut map = MapDocument::new(DocumentName::new("Cripta").unwrap());
        *map.layer_mut(LayerId::FIRST).unwrap().shapes_mut() = shapes;
        map
    }

    fn put_wall(map: &mut MapDocument, from: (f32, f32), to: (f32, f32), thickness: f32) {
        let wall = Wall::new(
            WallId::from_uuid(Uuid::from_u128(2)),
            vec![point(from.0, from.1), point(to.0, to.1)],
            false,
            WallThickness::new(thickness).unwrap(),
            black(),
            Vec::new(),
        )
        .unwrap();
        let layer = map.layer_mut(LayerId::SECOND).unwrap();
        layer.walls_mut().unwrap().push(wall);
    }

    fn put_object(map: &mut MapDocument, center: (f32, f32), size: (f32, f32)) {
        let object = PlacedObject {
            id: ObjectId::from_uuid(Uuid::from_u128(3)),
            asset: ObjectRef::Builtin {
                id: ObjectAssetId::new("pilar").unwrap(),
            },
            position: point(center.0, center.1),
            size: ObjectSize::new(size.0, size.1).unwrap(),
            rotation: Rotation::new(0.0).unwrap(),
            scale: ObjectScale::DEFAULT,
            flip_x: false,
            flip_y: false,
            light: None,
            blocks_light: false,
            tint: None,
            group: None,
        };
        let layer = map.layer_mut(LayerId::THIRD).unwrap();
        layer.objects_mut().unwrap().push(object);
    }

    fn put_light(map: &mut MapDocument, at: (f32, f32)) {
        let light = PointLight {
            id: LightId::from_uuid(Uuid::from_u128(4)),
            position: point(at.0, at.1),
            source: LightSource::DEFAULT,
        };
        let layer = map.layer_mut(LayerId::FOURTH).unwrap();
        layer.lights_mut().unwrap().push(light);
    }

    fn put_light_area(map: &mut MapDocument, min: (f32, f32), max: (f32, f32)) {
        let rect = WorldRect::from_corners(point(min.0, min.1), point(max.0, max.1));
        let area = LightArea {
            id: AreaId::from_uuid(Uuid::from_u128(5)),
            geometry: ShapeGeometry::rect(rect).unwrap(),
            effect: AreaEffect::MagicDarkness,
        };
        let layer = map.layer_mut(LayerId::FOURTH).unwrap();
        layer.areas_mut().unwrap().push(area);
    }

    fn options(area: AreaChoice) -> ExportOptions {
        ExportOptions {
            format: ImageFormat::Png,
            pixels_per_cell: PixelsPerCell::DEFAULT,
            layers: vec![
                LayerId::FIRST,
                LayerId::SECOND,
                LayerId::THIRD,
                LayerId::FOURTH,
            ],
            grid: true,
            lighting: true,
            token_layers: Vec::new(),
            area,
        }
    }

    fn content(map: &MapDocument) -> Result<ExportArea, RegionError> {
        export_region(map, &options(AreaChoice::Content))
    }

    #[test]
    fn room_of_10_by_6_cells_gets_a_one_cell_border_and_840_by_560_pixels() {
        let map = map_with_floor(vec![room((0.0, 0.0), (10.0, 6.0))]);
        let region = content(&map).unwrap();
        assert_eq!(region, area(-1, -1, 12, 8));
        let size = ImageSize::of(region, PixelsPerCell::DEFAULT);
        assert_eq!((size.width, size.height), (840, 560));
    }

    #[test]
    fn negative_fractional_content_grows_to_whole_cells() {
        let map = map_with_floor(vec![room((-3.5, -2.25), (-0.5, 0.5))]);
        assert_eq!(content(&map), Ok(area(-5, -4, 6, 6)));
    }

    #[test]
    fn outline_of_a_shape_grows_the_box_by_half_its_width() {
        let outline = ShapeStroke {
            paint: black(),
            width: StrokeWidth::new(1.0).unwrap(),
        };
        let shape = room((0.0, 0.0), (4.0, 4.0)).with_style(Some(black()), Some(outline));
        let map = map_with_floor(vec![shape]);
        assert_eq!(content(&map), Ok(area(-2, -2, 8, 8)));
    }

    #[test]
    fn blur_of_a_soft_brush_grows_the_box_past_the_brush_width() {
        // Largura 4 e desfoque total: o traço vai até 2 do ponto e o desfoque, mais 0,5.
        let softness = Softness::new(1.0).unwrap();
        let width = BrushWidth::new(4.0).unwrap();
        let path = BrushPath::new(vec![point(2.0, 2.0)], width, softness).unwrap();
        let id = ShapeId::from_uuid(Uuid::from_u128(6));
        let stroke = AreaFill::new(id, FloorGeometry::Brush(path), Some(black()), None);
        let map = map_with_floor(vec![stroke]);
        assert_eq!(content(&map), Ok(area(-2, -2, 8, 8)));
    }

    #[test]
    fn walls_count_with_their_thickness() {
        let mut map = map_with_floor(Vec::new());
        put_wall(&mut map, (0.0, 0.0), (4.0, 0.0), 1.0);
        assert_eq!(content(&map), Ok(area(-2, -2, 8, 4)));
    }

    fn open_door_of_four_cells() -> Opening {
        Opening {
            id: OpeningId::from_uuid(Uuid::from_u128(7)),
            kind: OpeningKind::Door,
            segment: 0,
            center: SegmentFraction::MIDDLE,
            width: OpeningWidth::new(4.0).unwrap(),
            sprite: OpeningSprite::DoorWood,
            open: true,
            flip_x: false,
            flip_y: false,
        }
    }

    #[test]
    fn open_door_leaf_that_leaves_the_wall_counts() {
        let mut map = map_with_floor(Vec::new());
        let wall = Wall::new(
            WallId::from_uuid(Uuid::from_u128(2)),
            vec![point(0.0, 0.0), point(4.0, 0.0)],
            false,
            WallThickness::new(1.0).unwrap(),
            black(),
            vec![open_door_of_four_cells()],
        );
        let layer = map.layer_mut(LayerId::SECOND).unwrap();
        layer.walls_mut().unwrap().push(wall.unwrap());
        // A folha de 4 células desce até y = 4.
        assert_eq!(content(&map), Ok(area(-2, -2, 8, 7)));
    }

    #[test]
    fn objects_count_with_their_size() {
        let mut map = map_with_floor(Vec::new());
        put_object(&mut map, (5.0, 5.0), (2.0, 2.0));
        assert_eq!(content(&map), Ok(area(3, 3, 4, 4)));
    }

    #[test]
    fn layer_left_out_of_the_list_does_not_grow_the_box() {
        let mut map = map_with_floor(vec![room((0.0, 0.0), (10.0, 6.0))]);
        put_object(&mut map, (30.0, 30.0), (1.0, 1.0));
        let mut chosen = options(AreaChoice::Content);
        chosen.layers = vec![LayerId::FIRST];
        assert_eq!(export_region(&map, &chosen), Ok(area(-1, -1, 12, 8)));
    }

    #[test]
    fn distant_light_and_light_area_do_not_grow_the_box() {
        let mut map = map_with_floor(vec![room((0.0, 0.0), (10.0, 6.0))]);
        put_light(&mut map, (50.0, 50.0));
        put_light_area(&mut map, (-40.0, -40.0), (-30.0, -30.0));
        assert_eq!(content(&map), Ok(area(-1, -1, 12, 8)));
    }

    fn put_note(map: &mut MapDocument, at: (f32, f32)) {
        let note = Note {
            id: NoteId::from_uuid(Uuid::from_u128(6)),
            position: point(at.0, at.1),
            text: NoteText::default(),
            icon: NoteIcon::Note,
            color: Color::rgb(0xd8, 0xb2, 0x5a),
        };
        let layer = map.layer_mut(LayerId::FIFTH).unwrap();
        layer.notes_mut().unwrap().push(note);
    }

    #[test]
    fn distant_note_grows_the_content_bounds_and_not_the_box() {
        let mut map = map_with_floor(vec![room((0.0, 0.0), (10.0, 6.0))]);
        put_note(&mut map, (50.0, 50.0));
        let mut chosen = options(AreaChoice::Content);
        chosen.layers.push(LayerId::FIFTH);
        assert_eq!(map.content_bounds().unwrap().max(), point(50.0, 50.0));
        assert_eq!(export_region(&map, &chosen), Ok(area(-1, -1, 12, 8)));
    }

    #[test]
    fn map_with_only_lights_is_empty() {
        let mut map = map_with_floor(Vec::new());
        put_light(&mut map, (1.0, 1.0));
        assert_eq!(content(&map), Err(RegionError::Empty));
    }

    #[test]
    fn no_chosen_layer_is_empty() {
        let map = map_with_floor(vec![room((0.0, 0.0), (10.0, 6.0))]);
        let mut chosen = options(AreaChoice::Content);
        chosen.layers = Vec::new();
        assert_eq!(export_region(&map, &chosen), Err(RegionError::Empty));
    }

    #[test]
    fn marked_area_ignores_the_content_and_adds_no_border() {
        let mut map = map_with_floor(vec![room((0.0, 0.0), (10.0, 6.0))]);
        map.set_export_area(Some(area(2, 3, 4, 5)));
        let marked = export_region(&map, &options(AreaChoice::Marked));
        assert_eq!(marked, Ok(area(2, 3, 4, 5)));
    }

    #[test]
    fn marked_choice_without_a_marked_area_is_refused() {
        let map = map_with_floor(vec![room((0.0, 0.0), (10.0, 6.0))]);
        let refused = export_region(&map, &options(AreaChoice::Marked));
        assert_eq!(refused, Err(RegionError::NoMarkedArea));
    }

    #[test]
    fn content_of_998_columns_fits_with_the_border() {
        let map = map_with_floor(vec![room((0.0, 0.0), (998.0, 1.0))]);
        assert_eq!(content(&map), Ok(area(-1, -1, 1000, 3)));
    }

    #[test]
    fn content_that_only_the_border_pushes_past_1000_cells_is_refused_citing_them() {
        let map = map_with_floor(vec![room((0.0, 0.0), (999.0, 1.0))]);
        let expected = RegionError::TooLarge {
            columns: 1001,
            rows: 3,
        };
        assert_eq!(content(&map), Err(expected));
    }

    #[test]
    fn content_wider_than_1000_cells_is_refused_citing_cells_with_the_border() {
        let map = map_with_floor(vec![room((0.0, 0.0), (1500.0, 2.0))]);
        let refused = content(&map).unwrap_err();
        assert_eq!(
            refused.to_string(),
            "drawing must fit 1..=1000 columns and rows, got 1502 × 4"
        );
    }

    #[test]
    fn content_outside_the_cell_range_is_refused() {
        let map = map_with_floor(vec![room((0.0, 0.0), (1.0e12, 1.0))]);
        assert!(matches!(content(&map), Err(RegionError::OutOfCellRange(_))));
    }
}
