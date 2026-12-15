//! A imagem de referência da exportação: um mapa pequeno com tudo o que o
//! render desenha, comparado pixel a pixel com `golden/mapa-de-referencia.png`.
//!
//! Quando a diferença é proposital, `DAIDALOS_BLESS_GOLDEN=1` regrava a
//! referência; quando falha, a imagem obtida fica ao lado, em `*.actual.png`.

use std::collections::HashMap;
use std::error::Error;
use std::io::Cursor;
use std::path::PathBuf;

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{
    AreaFill, BrushPath, BrushWidth, Color, DocumentName, FloorGeometry, LayerId, LightId,
    LightSource, LightingSettings, MapDocument, ObjectAssetId, ObjectId, ObjectRef, ObjectScale,
    ObjectSize, Opening, OpeningId, OpeningKind, OpeningWidth, Paint, PlacedObject, PointLight,
    Rotation, SegmentFraction, ShapeId, Softness, TextureId, TextureRef, TextureScale, Wall,
    WallId, WallThickness,
};
use daidalos_core::export::{
    AreaChoice, ExportOptions, ExportProgress, Flow, ImageFormat, export_image,
};
use daidalos_core::geometry::{PixelsPerCell, ShapeGeometry, WorldPoint, WorldRect};
use daidalos_core::render::RenderAssets;
use image::{ImageFormat as FileFormat, Rgba, RgbaImage};
use uuid::Uuid;

/// Quanto um canal pode diferir da referência.
const TOLERANCE: u8 = 2;
const REFERENCE: &str = "mapa-de-referencia.png";

type Outcome = Result<(), Box<dyn Error>>;

struct Images(HashMap<&'static str, Vec<u8>>);

impl RenderAssets for Images {
    fn texture(&self, _: &TextureRef) -> Option<&[u8]> {
        self.0.get("texture").map(Vec::as_slice)
    }

    fn object(&self, _: &ObjectRef) -> Option<&[u8]> {
        self.0.get("object").map(Vec::as_slice)
    }
}

struct Unattended;

impl ExportProgress for Unattended {
    fn report(&mut self, _: u8) -> Flow {
        Flow::Continue
    }
}

fn png(side: u32, color: impl Fn(u32, u32) -> [u8; 4]) -> Result<Vec<u8>, Box<dyn Error>> {
    let image = RgbaImage::from_fn(side, side, |x, y| Rgba(color(x, y)));
    let mut file = Cursor::new(Vec::new());
    image.write_to(&mut file, FileFormat::Png)?;
    Ok(file.into_inner())
}

/// Lajes em xadrez para o chão; um objeto de quadrantes, sem os cantos, que
/// denuncia giro ou espelhamento trocado.
fn images() -> Result<Images, Box<dyn Error>> {
    let slabs = png(64, |x, y| {
        match (x % 32 < 2 || y % 32 < 2, (x / 32 + y / 32) % 2) {
            (true, _) => [96, 90, 80, 255],
            (false, 0) => [168, 156, 136, 255],
            (false, _) => [150, 140, 122, 255],
        }
    })?;
    let table = png(64, |x, y| {
        let middle = 8..56;
        let corner = !middle.contains(&x) && !middle.contains(&y);
        let red = if x < 32 { 200 } else { 60 };
        let blue = if y < 32 { 60 } else { 200 };
        [red, 80, blue, if corner { 0 } else { 255 }]
    })?;
    Ok(Images(HashMap::from([
        ("texture", slabs),
        ("object", table),
    ])))
}

fn at(x: f32, y: f32) -> Result<WorldPoint, Box<dyn Error>> {
    Ok(WorldPoint::new(x, y)?)
}

fn stone(fallback: Color) -> Result<Paint, Box<dyn Error>> {
    Ok(Paint::Texture {
        texture: TextureRef::Builtin {
            id: TextureId::new("pedra")?,
        },
        scale: TextureScale::DEFAULT,
        fallback,
    })
}

fn floor() -> Result<EditCommand, Box<dyn Error>> {
    let rect = WorldRect::from_corners(at(0.0, 0.0)?, at(8.0, 6.0)?);
    let paint = stone(Color::rgb(150, 140, 122))?;
    let id = ShapeId::from_uuid(Uuid::from_u128(1));
    let shape = AreaFill::new(id, ShapeGeometry::rect(rect)?, Some(paint), None);
    Ok(EditCommand::AddShape {
        layer: LayerId::FIRST,
        shape,
    })
}

fn soft_stroke() -> Result<EditCommand, Box<dyn Error>> {
    let points = vec![at(1.0, 4.8)?, at(3.0, 3.8)?, at(5.0, 4.8)?];
    let path = BrushPath::new(points, BrushWidth::new(1.2)?, Softness::new(0.6)?)?;
    let paint = Paint::Solid(Color::rgb(120, 70, 40));
    let id = ShapeId::from_uuid(Uuid::from_u128(2));
    Ok(EditCommand::AddShape {
        layer: LayerId::FIRST,
        shape: AreaFill::new(id, FloorGeometry::Brush(path), Some(paint), None),
    })
}

fn opening(number: u128, kind: OpeningKind, segment: usize) -> Result<Opening, Box<dyn Error>> {
    Ok(Opening {
        id: OpeningId::from_uuid(Uuid::from_u128(number)),
        kind,
        segment,
        center: SegmentFraction::new(0.5)?,
        width: OpeningWidth::new(1.0)?,
    })
}

fn wall() -> Result<EditCommand, Box<dyn Error>> {
    let openings = vec![
        opening(11, OpeningKind::Door, 0)?,
        opening(12, OpeningKind::Window, 1)?,
    ];
    let wall = Wall::new(
        WallId::from_uuid(Uuid::from_u128(3)),
        vec![at(1.0, 1.0)?, at(6.0, 1.0)?, at(6.0, 5.0)?],
        false,
        WallThickness::new(0.25)?,
        Paint::Solid(Color::rgb(60, 52, 44)),
        openings,
    )?;
    Ok(EditCommand::AddWall {
        layer: LayerId::SECOND,
        wall,
    })
}

fn turned_table() -> Result<EditCommand, Box<dyn Error>> {
    let table = PlacedObject {
        id: ObjectId::from_uuid(Uuid::from_u128(4)),
        asset: ObjectRef::Builtin {
            id: ObjectAssetId::new("mesa")?,
        },
        position: at(2.8, 2.6)?,
        size: ObjectSize::new(2.0, 1.0)?,
        rotation: Rotation::new(30.0)?,
        scale: ObjectScale::new(1.0)?,
        flip_x: false,
        flip_y: false,
        light: None,
        blocks_light: false,
    };
    Ok(EditCommand::AddObjects {
        layer: LayerId::THIRD,
        objects: vec![table],
    })
}

/// Uma tocha dentro do canto das paredes, que fazem sombra para fora.
fn torch() -> Result<EditCommand, Box<dyn Error>> {
    let light = PointLight {
        id: LightId::from_uuid(Uuid::from_u128(5)),
        position: at(4.8, 2.4)?,
        source: LightSource::DEFAULT,
    };
    Ok(EditCommand::AddLights {
        layer: LayerId::FOURTH,
        lights: vec![light],
    })
}

fn reference_map() -> Result<MapDocument, Box<dyn Error>> {
    let mut map = MapDocument::new(DocumentName::new("Cripta")?);
    let lit = LightingSettings {
        enabled: true,
        ..LightingSettings::default()
    };
    let edits = [
        floor()?,
        soft_stroke()?,
        wall()?,
        turned_table()?,
        torch()?,
        EditCommand::SetLighting { settings: lit },
    ];
    for edit in edits {
        edit.apply(&mut map)?;
    }
    Ok(map)
}

fn everything() -> Result<ExportOptions, Box<dyn Error>> {
    Ok(ExportOptions {
        format: ImageFormat::Png,
        pixels_per_cell: PixelsPerCell::new(50.0)?,
        layers: vec![
            LayerId::FIRST,
            LayerId::SECOND,
            LayerId::THIRD,
            LayerId::FOURTH,
        ],
        grid: true,
        lighting: true,
        area: AreaChoice::Content,
    })
}

fn exported() -> Result<RgbaImage, Box<dyn Error>> {
    let mut file = Vec::new();
    export_image(
        &reference_map()?,
        &everything()?,
        &images()?,
        &mut Unattended,
        &mut file,
    )?;
    Ok(image::load_from_memory(&file)?.into_rgba8())
}

fn golden(name: &str) -> PathBuf {
    [env!("CARGO_MANIFEST_DIR"), "tests", "golden", name]
        .iter()
        .collect()
}

#[expect(
    clippy::disallowed_methods,
    reason = "só o teste lê o ambiente; o core de produção não"
)]
fn blessing() -> bool {
    std::env::var("DAIDALOS_BLESS_GOLDEN").is_ok_and(|value| value == "1")
}

/// Quantos pixels têm algum canal além da tolerância; todos, se o tamanho
/// mudou.
fn differing(found: &RgbaImage, expected: &RgbaImage) -> usize {
    if found.dimensions() != expected.dimensions() {
        return usize::MAX;
    }
    let far = |(a, b): (&u8, &u8)| a.abs_diff(*b) > TOLERANCE;
    let pixels = found.pixels().zip(expected.pixels());
    pixels
        .filter(|(a, b)| a.0.iter().zip(&b.0).any(far))
        .count()
}

#[test]
fn reference_map_exports_as_the_golden_image() -> Outcome {
    let found = exported()?;
    if blessing() {
        found.save(golden(REFERENCE))?;
        return Ok(());
    }
    let different = differing(&found, &image::open(golden(REFERENCE))?.into_rgba8());
    if different > 0 {
        let actual = golden("mapa-de-referencia.actual.png");
        found.save(&actual)?;
        let seen = actual.display();
        let message = format!("{different} pixels off by more than {TOLERANCE}; see {seen}");
        return Err(message.into());
    }
    Ok(())
}
