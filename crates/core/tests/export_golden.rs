//! A imagem de referência da exportação: um mapa pequeno com tudo o que o
//! render desenha, comparado pixel a pixel com `golden/mapa-de-referencia.png`,
//! e o mesmo mapa com notas na imagem do mestre, com `golden/imagem-do-mestre.png`.
//! A textura girada tem a sua: `golden/textura-girada.png`, e as aberturas
//! com sprite, `golden/aberturas-com-sprite.png`.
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
    LightSource, LightingSettings, MapDocument, Note, NoteIcon, NoteId, NoteText, ObjectAssetId,
    ObjectId, ObjectRef, ObjectScale, ObjectSize, Opening, OpeningId, OpeningKind, OpeningSprite,
    OpeningWidth, Paint, PlacedObject, PointLight, Rotation, SegmentFraction, ShapeId, Softness,
    TextureId, TextureOffset, TextureRef, TextureScale, Wall, WallId, WallThickness,
};
use daidalos_core::export::{
    AreaChoice, ExportOptions, ExportProgress, Flow, ImageFormat, export_image, export_master_image,
};
use daidalos_core::geometry::{PixelsPerCell, ShapeGeometry, WorldPoint, WorldRect};
use daidalos_core::render::RenderAssets;
use image::{ImageFormat as FileFormat, Rgba, RgbaImage};
use uuid::Uuid;

/// Quanto um canal pode diferir da referência.
const TOLERANCE: u8 = 2;
const REFERENCE: &str = "mapa-de-referencia.png";
const MASTER_REFERENCE: &str = "imagem-do-mestre.png";
const TURNED_REFERENCE: &str = "textura-girada.png";
const SPRITE_REFERENCE: &str = "aberturas-com-sprite.png";

type Outcome = Result<(), Box<dyn Error>>;

struct Images(HashMap<&'static str, Vec<u8>>);

impl RenderAssets for Images {
    fn texture(&self, _: &TextureRef) -> Option<&[u8]> {
        self.0.get("texture").map(Vec::as_slice)
    }

    fn object(&self, _: &ObjectRef) -> Option<&[u8]> {
        self.0.get("object").map(Vec::as_slice)
    }

    fn opening_sprite(&self, _: OpeningSprite) -> Option<&[u8]> {
        self.0.get("sprite").map(Vec::as_slice)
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
        rotation: Rotation::default(),
        offset: TextureOffset::default(),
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
        sprite: OpeningSprite::default_for(kind),
        open: false,
        flip_x: false,
        flip_y: false,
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
        tint: None,
        group: None,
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
        token_layers: Vec::new(),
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

type Sketch = ((f32, f32), NoteIcon, [u8; 3], &'static str);

const GOLD: [u8; 3] = [0xd8, 0xb2, 0x5a];
const RED: [u8; 3] = [0xd9, 0x57, 0x3b];

#[rustfmt::skip]
const NOTES: [Sketch; 6] = [
    ((1.8, 1.9), NoteIcon::Note, GOLD, "Sala dos sarcófagos. Cheira a sal e a cera velha."),
    ((3.6, 1.0), NoteIcon::Danger, RED, "Armadilha de fosso diante da porta.\nPercepção CD 15; 2d6 de queda."),
    ((6.9, 5.2), NoteIcon::Treasure, [0x8f, 0xae, 0x6b], "Cofre do rei: 340 po e o sinete de Halvard."),
    ((6.0, 3.0), NoteIcon::Secret, [0x7f, 0xa3, 0xc4], ""),
    ((2.0, 5.3), NoteIcon::Enemy, RED, "Maldição: AnticonstitucionalissimamenteInconstitucionalissimamente."),
    ((4.3, 4.0), NoteIcon::Key, GOLD, "A chave está com o sacristão."),
];

fn note((number, sketch): (u128, &Sketch)) -> Result<Note, Box<dyn Error>> {
    let &((x, y), icon, [red, green, blue], text) = sketch;
    Ok(Note {
        id: NoteId::from_uuid(Uuid::from_u128(number)),
        position: at(x, y)?,
        text: NoteText::new(text)?,
        icon,
        color: Color::rgb(red, green, blue),
    })
}

fn notes() -> Result<Vec<Note>, Box<dyn Error>> {
    (21..).zip(&NOTES).map(note).collect()
}

/// O mapa de referência com as notas na camada de Notas, postas pelo JSON.
fn annotated_map() -> Result<MapDocument, Box<dyn Error>> {
    let mut json = serde_json::to_value(reference_map()?)?;
    json["layers"][4]["content"]["notes"] = serde_json::to_value(notes()?)?;
    Ok(serde_json::from_value(json)?)
}

fn exported_master() -> Result<RgbaImage, Box<dyn Error>> {
    let mut options = everything()?;
    options.layers.push(LayerId::FIFTH);
    let mut file = Vec::new();
    export_master_image(
        &annotated_map()?,
        &options,
        &images()?,
        &mut Unattended,
        &mut file,
    )?;
    Ok(image::load_from_memory(&file)?.into_rgba8())
}

fn compare(found: &RgbaImage, reference: &str) -> Outcome {
    if blessing() {
        found.save(golden(reference))?;
        return Ok(());
    }
    let different = differing(found, &image::open(golden(reference))?.into_rgba8());
    if different > 0 {
        let actual = golden(&reference.replace(".png", ".actual.png"));
        found.save(&actual)?;
        let seen = actual.display();
        let message = format!("{different} pixels off by more than {TOLERANCE}; see {seen}");
        return Err(message.into());
    }
    Ok(())
}

/// Lajes giradas 45° e deslocadas num retângulo sobre o fundo.
fn turned_floor_map() -> Result<MapDocument, Box<dyn Error>> {
    let mut paint = stone(Color::rgb(150, 140, 122))?;
    if let Paint::Texture {
        rotation, offset, ..
    } = &mut paint
    {
        *rotation = Rotation::new(45.0)?;
        *offset = TextureOffset::new(0.5, 0.25)?;
    }
    let rect = WorldRect::from_corners(at(0.0, 0.0)?, at(6.0, 4.0)?);
    let id = ShapeId::from_uuid(Uuid::from_u128(1));
    let shape = AreaFill::new(id, ShapeGeometry::rect(rect)?, Some(paint), None);
    let mut map = MapDocument::new(DocumentName::new("Cripta")?);
    let layer = LayerId::FIRST;
    EditCommand::AddShape { layer, shape }.apply(&mut map)?;
    Ok(map)
}

fn exported_turned() -> Result<RgbaImage, Box<dyn Error>> {
    let mut file = Vec::new();
    export_image(
        &turned_floor_map()?,
        &everything()?,
        &images()?,
        &mut Unattended,
        &mut file,
    )?;
    Ok(image::load_from_memory(&file)?.into_rgba8())
}

/// Folha de teste, sem simetria: clara na dobradiça, escura na ponta, uma
/// maçaneta embaixo e transparente em cima e embaixo.
fn leaf_art() -> Result<Vec<u8>, Box<dyn Error>> {
    let image = RgbaImage::from_fn(280, 160, |x, y| {
        let inside = (40..120).contains(&y);
        let knob = (210..250).contains(&x) && (120..140).contains(&y);
        Rgba(match (inside, knob, x < 140) {
            (_, true, _) => [220, 180, 60, 255],
            (false, false, _) => [0, 0, 0, 0],
            (true, false, true) => [190, 120, 60, 255],
            (true, false, false) => [110, 70, 40, 255],
        })
    });
    let mut file = Cursor::new(Vec::new());
    image.write_to(&mut file, FileFormat::Png)?;
    Ok(file.into_inner())
}

/// Três paredes: porta espelhada, porta aberta e janela.
fn openings_map() -> Result<MapDocument, Box<dyn Error>> {
    let mut mirrored = opening(11, OpeningKind::Door, 0)?;
    mirrored.flip_x = true;
    let mut open = opening(12, OpeningKind::Door, 0)?;
    open.open = true;
    let window = opening(13, OpeningKind::Window, 0)?;
    let mut map = MapDocument::new(DocumentName::new("Cripta")?);
    for (number, hole, y) in [(1, mirrored, 1.0), (2, open, 2.5), (3, window, 5.0)] {
        let wall = Wall::new(
            WallId::from_uuid(Uuid::from_u128(number)),
            vec![at(0.0, y)?, at(4.0, y)?],
            false,
            WallThickness::new(0.25)?,
            Paint::Solid(Color::rgb(60, 52, 44)),
            vec![hole],
        )?;
        let layer = LayerId::SECOND;
        EditCommand::AddWall { layer, wall }.apply(&mut map)?;
    }
    Ok(map)
}

#[test]
fn openings_with_sprite_export_as_the_golden_image() -> Outcome {
    let mut pictures = images()?;
    pictures.0.insert("sprite", leaf_art()?);
    let mut file = Vec::new();
    export_image(
        &openings_map()?,
        &everything()?,
        &pictures,
        &mut Unattended,
        &mut file,
    )?;
    let found = image::load_from_memory(&file)?.into_rgba8();
    compare(&found, SPRITE_REFERENCE)
}

#[test]
fn turned_texture_exports_as_the_golden_image() -> Outcome {
    compare(&exported_turned()?, TURNED_REFERENCE)
}

#[test]
fn reference_map_exports_as_the_golden_image() -> Outcome {
    compare(&exported()?, REFERENCE)
}

#[test]
fn annotated_map_exports_as_the_golden_master_image() -> Outcome {
    compare(&exported_master()?, MASTER_REFERENCE)
}
