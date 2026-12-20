use std::io::ErrorKind;

use super::*;
use crate::commands::EditCommand;
use crate::document::{
    AreaFill, Color, DocumentName, LayerId, ObjectAssetId, ObjectId, ObjectRef, ObjectScale,
    ObjectSize, Paint, PlacedObject, Rotation, ShapeId, TextureId, TextureOffset, TextureRef,
    TextureScale,
};
use crate::geometry::{PixelsPerCell, ShapeGeometry, WorldPoint, WorldRect};
use crate::render::{TileRect, render_tile};
use crate::texture::png_of;

/// Uma textura de ruído para todo pedido de textura, e nenhum objeto.
struct NoiseAssets(Vec<u8>);

impl NoiseAssets {
    fn new() -> Self {
        let shade = |at: u32| at.wrapping_mul(2_654_435_761).to_be_bytes()[0];
        let pixels: Vec<_> = (0..64 * 64)
            .map(|at| [shade(at), shade(at + 7), shade(at + 13), 255])
            .collect();
        Self(png_of(64, &pixels))
    }
}

impl RenderAssets for NoiseAssets {
    fn texture(&self, _: &TextureRef) -> Option<&[u8]> {
        Some(&self.0)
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

/// Disco que enche: aceita `room` bytes e depois recusa.
struct FullDisk {
    room: usize,
}

impl Write for FullDisk {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.room == 0 {
            return Err(io::Error::new(ErrorKind::StorageFull, "disk is full"));
        }
        let taken = bytes.len().min(self.room);
        self.room -= taken;
        Ok(taken)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn noise_paint() -> Paint {
    Paint::Texture {
        texture: TextureRef::Builtin {
            id: TextureId::new("ruido").unwrap(),
        },
        scale: TextureScale::DEFAULT,
        fallback: Color::rgb(90, 90, 90),
        rotation: Rotation::default(),
        offset: TextureOffset::default(),
    }
}

fn floor(columns: f32, rows: f32) -> MapDocument {
    let mut map = MapDocument::new(DocumentName::new("Cripta").unwrap());
    let corner = |x, y| WorldPoint::new(x, y).unwrap();
    let rect = WorldRect::from_corners(corner(0.0, 0.0), corner(columns, rows));
    let shape = AreaFill::new(
        ShapeId::from_uuid(uuid::Uuid::from_u128(1)),
        ShapeGeometry::rect(rect).unwrap(),
        Some(noise_paint()),
        None,
    );
    let layer = LayerId::FIRST;
    EditCommand::AddShape { layer, shape }
        .apply(&mut map)
        .unwrap();
    map
}

/// Imagem de 200 × 600 px: duas faixas.
fn map() -> MapDocument {
    floor(2.0, 10.0)
}

fn options(format: ImageFormat) -> ExportOptions {
    ExportOptions {
        format,
        pixels_per_cell: PixelsPerCell::new(50.0).unwrap(),
        layers: vec![LayerId::FIRST, LayerId::THIRD],
        grid: true,
        lighting: true,
        token_layers: Vec::new(),
        area: AreaChoice::Content,
    }
}

fn export_to(
    map: &MapDocument,
    options: &ExportOptions,
    destination: &mut impl Write,
) -> Result<ExportReport, ExportError> {
    let assets = NoiseAssets::new();
    export_image(map, options, &assets, &mut Recorded::default(), destination)
}

fn exported(map: &MapDocument, options: &ExportOptions) -> Vec<u8> {
    let mut file = Vec::new();
    export_to(map, options, &mut file).unwrap();
    file
}

fn decoded(file: &[u8]) -> image::RgbImage {
    image::load_from_memory(file).unwrap().into_rgb8()
}

fn formats() -> [ImageFormat; 4] {
    let quality = Quality::DEFAULT;
    [
        ImageFormat::Png,
        ImageFormat::Jpeg { quality },
        ImageFormat::Webp { quality },
        ImageFormat::WebpLossless,
    ]
}

#[test]
fn each_format_has_its_signature_and_the_size_of_the_region() {
    let signature: [(usize, &[u8]); 4] = [
        (0, b"\x89PNG"),
        (0, &[0xFF, 0xD8, 0xFF]),
        (12, b"VP8 "),
        (12, b"VP8L"),
    ];
    for (format, (at, mark)) in formats().into_iter().zip(signature) {
        let file = exported(&map(), &options(format));
        assert_eq!(&file[at..at + mark.len()], mark, "{format:?}");
        // 2 × 10 células, mais 1 de borda de cada lado, a 50 px.
        assert_eq!(decoded(&file).dimensions(), (200, 600), "{format:?}");
    }
}

#[test]
fn png_and_lossless_webp_keep_every_drawn_pixel() {
    let (map, png) = (map(), options(ImageFormat::Png));
    let source = NoiseAssets::new();
    let (view, _) = planned(&map, &png).unwrap();
    let whole = TileRect {
        x: 0,
        y: 0,
        width: 200,
        height: 600,
    };
    let drawn = render_tile(&view, &mut AssetCache::new(&source), whole).unwrap();
    let expected: Vec<u8> = drawn
        .rgba()
        .chunks(4)
        .flat_map(|pixel| &pixel[..3])
        .copied()
        .collect();
    for format in [ImageFormat::Png, ImageFormat::WebpLossless] {
        let file = exported(&map, &options(format));
        assert!(decoded(&file).into_raw() == expected, "{format:?}");
    }
}

#[test]
fn grid_and_lighting_choices_change_the_picture() {
    let mut dark = map();
    let mut settings = dark.lighting();
    settings.enabled = true;
    EditCommand::SetLighting { settings }
        .apply(&mut dark)
        .unwrap();
    let chosen = options(ImageFormat::Png);
    let drawn = exported(&dark, &chosen);
    let mut without = chosen.clone();
    without.grid = false;
    assert!(exported(&dark, &without) != drawn, "grid");
    without = chosen;
    without.lighting = false;
    assert!(exported(&dark, &without) != drawn, "lighting");
}

#[test]
fn lower_quality_gives_a_smaller_file() {
    let lossy: [fn(Quality) -> ImageFormat; 2] = [
        |quality| ImageFormat::Jpeg { quality },
        |quality| ImageFormat::Webp { quality },
    ];
    for format in lossy {
        let sized = |value| {
            let quality = Quality::new(value).unwrap();
            exported(&map(), &options(format(quality))).len()
        };
        assert!(sized(10) < sized(90), "{} vs {}", sized(10), sized(90));
    }
}

fn barrel_without_image() -> PlacedObject {
    PlacedObject {
        id: ObjectId::from_uuid(uuid::Uuid::from_u128(2)),
        asset: ObjectRef::Builtin {
            id: ObjectAssetId::new("barril").unwrap(),
        },
        position: WorldPoint::new(1.0, 9.2).unwrap(),
        size: ObjectSize::new(1.0, 2.0).unwrap(),
        rotation: Rotation::new(0.0).unwrap(),
        scale: ObjectScale::new(1.0).unwrap(),
        flip_x: false,
        flip_y: false,
        light: None,
        blocks_light: false,
        tint: None,
        group: None,
    }
}

#[test]
fn missing_object_is_counted_once_across_strips() {
    let mut map = map();
    let add = EditCommand::AddObjects {
        layer: LayerId::THIRD,
        objects: vec![barrel_without_image()],
    };
    add.apply(&mut map).unwrap();
    let report = export_to(&map, &options(ImageFormat::Png), &mut Vec::new()).unwrap();
    assert_eq!(report.missing_objects, 1);
}

#[test]
fn progress_only_goes_up_and_ends_at_100() {
    let mut progress = Recorded::default();
    let options = options(ImageFormat::Png);
    let assets = NoiseAssets::new();
    export_image(&map(), &options, &assets, &mut progress, &mut Vec::new()).unwrap();
    // 600 linhas: a faixa de 512 e a de 88, depois a codificação.
    assert_eq!(progress.seen, [76, 90, 100]);
}

#[test]
fn cancelling_at_any_strip_writes_nothing() {
    for strip in [1, 2] {
        let mut progress = Recorded {
            cancel_at: Some(strip),
            ..Recorded::default()
        };
        let mut file = Vec::new();
        let options = options(ImageFormat::Png);
        let assets = NoiseAssets::new();
        let result = export_image(&map(), &options, &assets, &mut progress, &mut file);
        assert!(matches!(result, Err(ExportError::Cancelled)), "{result:?}");
        assert_eq!((progress.seen.len(), file.len()), (strip, 0));
    }
}

#[test]
fn webp_over_16383_px_is_refused_before_drawing() {
    let wide = floor(326.0, 1.0);
    let mut progress = Recorded::default();
    let mut file = Vec::new();
    let options = options(ImageFormat::WebpLossless);
    let assets = NoiseAssets::new();
    let result = export_image(&wide, &options, &assets, &mut progress, &mut file);
    assert!(
        matches!(
            result,
            Err(ExportError::OverFormat {
                width: 16_400,
                height: 150,
                max_side: 16_383
            })
        ),
        "{result:?}"
    );
    assert_eq!((progress.seen.len(), file.len()), (0, 0));
}

#[test]
fn map_without_a_marked_area_refuses_to_export_it() {
    let mut options = options(ImageFormat::Png);
    options.area = AreaChoice::Marked;
    let result = export_to(&map(), &options, &mut Vec::new());
    assert!(
        matches!(result, Err(ExportError::Region(RegionError::NoMarkedArea))),
        "{result:?}"
    );
}

#[test]
fn destination_error_comes_up_with_its_kind_and_message() {
    for format in formats() {
        for room in [0, 100] {
            let mut disk = FullDisk { room };
            let error = export_to(&map(), &options(format), &mut disk).unwrap_err();
            assert!(
                matches!(&error, ExportError::Write(cause) if cause.kind() == ErrorKind::StorageFull),
                "{format:?} with {room} bytes: {error:?}"
            );
            assert!(error.to_string().contains("disk is full"), "{error}");
        }
    }
}
