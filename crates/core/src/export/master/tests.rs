use super::*;
use crate::commands::EditCommand;
use crate::document::{
    AreaFill, Color, DocumentName, ExportArea, LayerId, Note, NoteIcon, NoteId, NoteText,
    ObjectRef, Paint, ShapeId, TextureRef,
};
use crate::export::{AreaChoice, Flow, ImageFormat, export_image};
use crate::geometry::{CellCoord, PixelsPerCell, ShapeGeometry, WorldPoint, WorldRect};

struct NoImages;

impl RenderAssets for NoImages {
    fn texture(&self, _: &TextureRef) -> Option<&[u8]> {
        None
    }

    fn object(&self, _: &ObjectRef) -> Option<&[u8]> {
        None
    }
}

#[derive(Default)]
struct Recorded {
    seen: Vec<u8>,
    cancel_at: Option<usize>,
}

impl ExportProgress for Recorded {
    fn report(&mut self, percent: u8) -> Flow {
        self.seen.push(percent);
        if self.cancel_at == Some(self.seen.len()) {
            return Flow::Cancel;
        }
        Flow::Continue
    }
}

const RED: Color = Color::rgb(0xd9, 0x57, 0x3b);
const LEGEND: [u8; 3] = [0xf1, 0xea, 0xdb];

fn note(id: u128, x: f32, y: f32, text: &str) -> Note {
    Note {
        id: NoteId::from_uuid(uuid::Uuid::from_u128(id)),
        position: WorldPoint::new(x, y).unwrap(),
        text: NoteText::new(text).unwrap(),
        icon: NoteIcon::Danger,
        color: RED,
    }
}

/// Um chão de `columns` × `rows` células com as notas na camada de Notas.
fn map_with(columns: f32, rows: f32, notes: &[Note]) -> MapDocument {
    let mut map = MapDocument::new(DocumentName::new("Cripta").unwrap());
    let corner = |x, y| WorldPoint::new(x, y).unwrap();
    let rect = WorldRect::from_corners(corner(0.0, 0.0), corner(columns, rows));
    let shape = AreaFill::new(
        ShapeId::from_uuid(uuid::Uuid::from_u128(1)),
        ShapeGeometry::rect(rect).unwrap(),
        Some(Paint::Solid(Color::rgb(80, 60, 40))),
        None,
    );
    let layer = LayerId::FIRST;
    EditCommand::AddShape { layer, shape }
        .apply(&mut map)
        .unwrap();
    let mut json = serde_json::to_value(&map).unwrap();
    json["layers"][4]["content"]["notes"] = serde_json::to_value(notes).unwrap();
    serde_json::from_value(json).unwrap()
}

fn three_notes() -> [Note; 3] {
    [
        note(1, 1.5, 1.5, "Armadilha de fosso"),
        note(2, 4.5, 2.5, "Cofre do rei"),
        note(3, 6.5, 4.5, "Porta secreta"),
    ]
}

fn options() -> ExportOptions {
    ExportOptions {
        format: ImageFormat::Png,
        pixels_per_cell: PixelsPerCell::new(50.0).unwrap(),
        layers: vec![LayerId::FIRST, LayerId::FIFTH],
        grid: false,
        lighting: false,
        token_layers: Vec::new(),
        area: AreaChoice::Content,
    }
}

fn master(map: &MapDocument, options: &ExportOptions) -> Vec<u8> {
    let mut file = Vec::new();
    let mut progress = Recorded::default();
    export_master_image(map, options, &NoImages, &mut progress, &mut file).unwrap();
    file
}

fn players(map: &MapDocument, options: &ExportOptions) -> Vec<u8> {
    let mut file = Vec::new();
    export_image(map, options, &NoImages, &mut Recorded::default(), &mut file).unwrap();
    file
}

fn decoded(file: &[u8]) -> image::RgbImage {
    image::load_from_memory(file).unwrap().into_rgb8()
}

fn size_of(map: &MapDocument, options: &ExportOptions) -> (u32, u32) {
    let size = master_image_size(map, options).unwrap();
    (size.width, size.height)
}

/// A altura de um mapa de 1 × 1 célula (3 × 3 com a borda) com uma nota só: o
/// mapa é baixo, então é a legenda que manda.
fn legend_height(text: &str) -> u32 {
    size_of(&map_with(1.0, 1.0, &[note(1, 0.5, 0.5, text)]), &options()).1
}

fn has_color(picture: &image::RgbImage, color: Color) -> bool {
    let wanted = [color.red(), color.green(), color.blue()];
    picture.pixels().any(|pixel| pixel.0 == wanted)
}

#[test]
fn three_notes_at_50_px_per_cell_add_a_column_of_400_px() {
    let map = map_with(8.0, 6.0, &three_notes());
    let plain = decoded(&players(&map, &options()));
    let sheet = decoded(&master(&map, &options()));
    assert_eq!(plain.dimensions(), (500, 400));
    assert_eq!(sheet.dimensions(), (900, 400));
}

#[test]
fn pins_are_drawn_over_the_map_in_the_color_of_the_note() {
    let map = map_with(8.0, 6.0, &three_notes());
    assert!(!has_color(&decoded(&players(&map, &options())), RED));
    let sheet = decoded(&master(&map, &options()));
    // Dentro do pino da nota 1 (centro em 125, 125; lado de 35 px), na margem
    // entre o contorno e o ícone.
    assert_eq!(sheet.get_pixel(111, 137).0, [0xd9, 0x57, 0x3b]);
}

#[test]
fn pins_are_drawn_over_the_darkness() {
    let mut map = map_with(8.0, 6.0, &three_notes());
    let mut settings = map.lighting();
    settings.enabled = true;
    EditCommand::SetLighting { settings }
        .apply(&mut map)
        .unwrap();
    let mut dark = options();
    dark.lighting = true;
    let sheet = decoded(&master(&map, &dark));
    assert_eq!(sheet.get_pixel(111, 137).0, [0xd9, 0x57, 0x3b]);
}

#[test]
fn legend_column_has_the_parchment_background_the_text_and_the_pins() {
    let map = map_with(8.0, 6.0, &three_notes());
    let sheet = decoded(&master(&map, &options()));
    assert_eq!(sheet.get_pixel(899, 399).0, LEGEND);
    let column = image::imageops::crop_imm(&sheet, 500, 0, 400, 400).to_image();
    assert!(has_color(&column, RED));
    assert!(column.pixels().any(|pixel| pixel.0[0] < 0x50));
}

#[test]
fn map_without_notes_is_byte_for_byte_the_players_image() {
    let map = map_with(8.0, 6.0, &[]);
    assert_eq!(master(&map, &options()), players(&map, &options()));
    assert_eq!(size_of(&map, &options()), (500, 400));
}

#[test]
fn notes_layer_out_of_the_chosen_layers_draws_no_pin_and_no_column() {
    let map = map_with(8.0, 6.0, &three_notes());
    let mut without = options();
    without.layers = vec![LayerId::FIRST];
    assert_eq!(master(&map, &without), players(&map, &without));
}

#[test]
fn players_image_does_not_change_when_the_map_gains_notes() {
    let with_notes = map_with(8.0, 6.0, &three_notes());
    let without = map_with(8.0, 6.0, &[]);
    assert_eq!(
        players(&with_notes, &options()),
        players(&without, &options())
    );
}

/// O mapa de 8 × 6 com as notas e os 4 × 4 do canto marcados para exportar.
fn marked_with(notes: &[Note]) -> MapDocument {
    let area = ExportArea::new(CellCoord::new(0, 0), 4, 4).unwrap();
    let mut map = map_with(8.0, 6.0, notes);
    EditCommand::SetExportArea { area: Some(area) }
        .apply(&mut map)
        .unwrap();
    map
}

fn marked() -> ExportOptions {
    ExportOptions {
        token_layers: Vec::new(),
        area: AreaChoice::Marked,
        ..options()
    }
}

#[test]
fn note_outside_the_marked_area_stays_out_of_the_pins_and_the_legend() {
    let map = marked_with(&[note(1, 6.5, 4.5, "Fora da área")]);
    assert_eq!(master(&map, &marked()), players(&map, &marked()));
}

#[test]
fn note_outside_the_marked_area_does_not_renumber_the_ones_inside() {
    let outside = note(1, 6.5, 4.5, "Fora da área");
    let inside = note(2, 1.5, 1.5, "Dentro");
    let marked = marked();
    // A nota de dentro é a 2 nos dois primeiros mapas e a 1 no terceiro.
    let as_second = marked_with(&[outside, inside.clone()]);
    let other_second = marked_with(&[note(9, 7.5, 5.5, "Outra"), inside.clone()]);
    let as_first = marked_with(&[inside]);
    assert_eq!(master(&as_second, &marked), master(&other_second, &marked));
    assert_ne!(master(&as_second, &marked), master(&as_first, &marked));
}

#[test]
fn legend_of_40_notes_grows_the_image_below_a_map_of_4_by_3_cells() {
    let notes: Vec<Note> = (1..=40).map(|id| note(id, 2.0, 1.5, "Rato")).collect();
    let map = map_with(4.0, 3.0, &notes);
    let plain = decoded(&players(&map, &options()));
    let sheet = decoded(&master(&map, &options()));
    assert_eq!(plain.dimensions(), (300, 250));
    assert_eq!(sheet.width(), 700);
    assert!(sheet.height() > 40 * 28, "{}", sheet.height());
    assert_eq!(sheet.get_pixel(10, sheet.height() - 1).0, LEGEND);
    // O mapa fica no topo: o canto dele é o mesmo da imagem dos jogadores.
    assert_eq!(sheet.get_pixel(0, 0), plain.get_pixel(0, 0));
}

#[test]
fn pin_on_the_bottom_edge_does_not_spill_below_the_map() {
    let area = ExportArea::new(CellCoord::new(0, 0), 4, 2).unwrap();
    let notes: Vec<Note> = (1..=40).map(|id| note(id, 2.0, 2.0, "Rato")).collect();
    let mut map = map_with(4.0, 2.0, &notes);
    EditCommand::SetExportArea { area: Some(area) }
        .apply(&mut map)
        .unwrap();
    let mut marked = options();
    marked.area = AreaChoice::Marked;
    let sheet = decoded(&master(&map, &marked));
    assert_eq!(sheet.get_pixel(88, 110).0, LEGEND);
    assert_eq!(sheet.get_pixel(88, 90).0, [0xd9, 0x57, 0x3b]);
}

#[test]
fn empty_text_takes_less_room_than_five_lines() {
    let empty = legend_height("");
    let five = legend_height("um\ndois\ntrês\nquatro\ncinco");
    assert!(empty < five, "{empty} vs {five}");
}

#[test]
fn word_of_200_chars_without_spaces_is_broken_inside_the_column() {
    let map = map_with(1.0, 1.0, &[note(1, 0.5, 0.5, &"m".repeat(200))]);
    let sheet = decoded(&master(&map, &options()));
    assert_eq!(sheet.width(), 550);
    // Numa linha só, a legenda caberia nos 150 px do mapa.
    assert_eq!(legend_height("m"), 150);
    assert!(sheet.height() > 200, "{}", sheet.height());
    let edge = image::imageops::crop_imm(&sheet, 544, 0, 6, sheet.height()).to_image();
    assert!(edge.pixels().all(|pixel| pixel.0 == LEGEND));
}

#[test]
fn accented_text_is_drawn_with_its_accents() {
    let draw = |text| master(&map_with(1.0, 1.0, &[note(1, 0.5, 0.5, text)]), &options());
    assert_ne!(draw("ção"), draw("cao"));
}

#[test]
fn webp_with_the_column_over_16383_px_is_refused_before_drawing() {
    // 320 células a 50 px dão 16.100 px com a borda; a legenda soma 400.
    let map = map_with(320.0, 1.0, &[note(1, 0.5, 0.5, "Ponte")]);
    let mut webp = options();
    webp.format = ImageFormat::WebpLossless;
    let mut progress = Recorded::default();
    let mut file = Vec::new();
    let result = export_master_image(&map, &webp, &NoImages, &mut progress, &mut file);
    assert!(
        matches!(
            result,
            Err(ExportError::OverFormat {
                width: 16_500,
                max_side: 16_383,
                ..
            })
        ),
        "{result:?}"
    );
    assert_eq!((progress.seen.len(), file.len()), (0, 0));
}

#[test]
fn reported_size_is_the_size_of_the_file_in_every_format() {
    let notes: Vec<Note> = (1..=12)
        .map(|id| note(id, 2.0, 1.5, "Rato gordo"))
        .collect();
    let map = map_with(4.0, 3.0, &notes);
    let quality = crate::export::Quality::DEFAULT;
    let formats = [
        ImageFormat::Png,
        ImageFormat::Jpeg { quality },
        ImageFormat::Webp { quality },
        ImageFormat::WebpLossless,
    ];
    for format in formats {
        let mut chosen = options();
        chosen.format = format;
        let file = decoded(&master(&map, &chosen));
        assert_eq!(file.dimensions(), size_of(&map, &chosen), "{format:?}");
    }
}

#[test]
fn progress_counts_the_strips_of_the_grown_image_and_ends_at_100() {
    let notes: Vec<Note> = (1..=40).map(|id| note(id, 2.0, 1.5, "Rato")).collect();
    let map = map_with(4.0, 3.0, &notes);
    let strips = size_of(&map, &options()).1.div_ceil(512);
    let mut progress = Recorded::default();
    export_master_image(&map, &options(), &NoImages, &mut progress, &mut Vec::new()).unwrap();
    assert!(strips > 1);
    assert_eq!(progress.seen.len(), usize::try_from(strips).unwrap() + 1);
    assert_eq!(progress.seen[progress.seen.len() - 2..], [90, 100]);
}

#[test]
fn cancelling_at_a_strip_writes_nothing() {
    let map = map_with(8.0, 6.0, &three_notes());
    let mut progress = Recorded {
        cancel_at: Some(1),
        ..Recorded::default()
    };
    let mut file = Vec::new();
    let result = export_master_image(&map, &options(), &NoImages, &mut progress, &mut file);
    assert!(matches!(result, Err(ExportError::Cancelled)), "{result:?}");
    assert_eq!(file.len(), 0);
}

#[test]
fn map_without_a_marked_area_has_no_master_size() {
    let mut marked = options();
    marked.area = AreaChoice::Marked;
    let result = master_image_size(&map_with(1.0, 1.0, &[]), &marked);
    assert!(
        matches!(
            result,
            Err(ExportError::Region(
                crate::export::RegionError::NoMarkedArea
            ))
        ),
        "{result:?}"
    );
}
