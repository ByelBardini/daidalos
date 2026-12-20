//! O `.lkmap` pela API pública: os mesmos campos do exemplo do contrato do
//! arquivo, o mesmo que o teste do Lorkarium lê.

use std::error::Error;

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{
    AreaFill, Color, DocumentName, LayerId, LightId, LightSource, MapDocument, ObjectRef, Opening,
    OpeningId, OpeningKind, OpeningSprite, OpeningWidth, Paint, PointLight, SegmentFraction,
    ShapeId, TextureRef, Wall, WallId, WallThickness,
};
use daidalos_core::export::{
    AreaChoice, ExportOptions, ExportProgress, Flow, ImageFormat, export_lorkarium,
};
use daidalos_core::geometry::{PixelsPerCell, ShapeGeometry, WorldPoint, WorldRect};
use daidalos_core::render::RenderAssets;
use serde_json::Value;
use uuid::Uuid;

/// O exemplo de referência do contrato, sem o `data` da imagem.
const EXAMPLE: &str = r##"{
  "format": "lorkarium-map",
  "formatVersion": 1,
  "name": "Cripta do Rei Afogado",
  "grid": { "widthCells": 12, "heightCells": 8, "visible": true, "opacity": 25 },
  "vision": "dark",
  "background": { "type": "image/webp", "data": "" },
  "walls": [
    { "kind": "wall", "shape": "freehand", "x": 1, "y": 1, "width": 10, "height": 6, "points": [[0, 0], [10, 0], [10, 6]], "doorState": null },
    { "kind": "door", "shape": "line", "x": 5.5, "y": 7, "width": 1, "height": 0, "points": [[0, 0], [1, 0]], "doorState": "open" },
    { "kind": "grate", "shape": "line", "x": 1, "y": 3, "width": 0, "height": 1, "points": [[0, 0], [0, 1]], "doorState": null }
  ],
  "lights": [{ "x": 6, "y": 4, "bright": 2, "dim": 2, "color": "#ffd9a0" }],
  "tokenImages": [],
  "tokens": []
}"##;

struct NoImages;

impl RenderAssets for NoImages {
    fn texture(&self, _: &TextureRef) -> Option<&[u8]> {
        None
    }

    fn object(&self, _: &ObjectRef) -> Option<&[u8]> {
        None
    }
}

struct Unattended;

impl ExportProgress for Unattended {
    fn report(&mut self, _: u8) -> Flow {
        Flow::Continue
    }
}

fn keys(value: &Value) -> Vec<&String> {
    value
        .as_object()
        .map(|object| object.keys().collect())
        .unwrap_or_default()
}

type Outcome = Result<(), Box<dyn Error>>;

fn at(x: f32, y: f32) -> Result<WorldPoint, Box<dyn Error>> {
    Ok(WorldPoint::new(x, y)?)
}

fn stone() -> Paint {
    Paint::Solid(Color::rgb(80, 60, 40))
}

fn add_floor(map: &mut MapDocument) -> Outcome {
    let corners = WorldRect::from_corners(at(0.0, 0.0)?, at(10.0, 6.0)?);
    let shape = AreaFill::new(
        ShapeId::from_uuid(Uuid::from_u128(1)),
        ShapeGeometry::rect(corners)?,
        Some(stone()),
        None,
    );
    let layer = LayerId::FIRST;
    EditCommand::AddShape { layer, shape }.apply(map)?;
    Ok(())
}

fn open_door() -> Opening {
    Opening {
        id: OpeningId::from_uuid(Uuid::from_u128(2)),
        kind: OpeningKind::Door,
        segment: 0,
        center: SegmentFraction::MIDDLE,
        width: OpeningWidth::DEFAULT,
        sprite: OpeningSprite::DoorWood,
        open: true,
        flip_x: false,
        flip_y: false,
    }
}

fn add_wall(map: &mut MapDocument) -> Outcome {
    let wall = Wall::new(
        WallId::from_uuid(Uuid::from_u128(3)),
        vec![at(0.0, 6.0)?, at(10.0, 6.0)?],
        false,
        WallThickness::DEFAULT,
        stone(),
        vec![open_door()],
    )?;
    let layer = LayerId::SECOND;
    EditCommand::AddWall { layer, wall }.apply(map)?;
    Ok(())
}

fn add_light(map: &mut MapDocument) -> Outcome {
    let light = PointLight {
        id: LightId::from_uuid(Uuid::from_u128(4)),
        position: at(5.0, 3.0)?,
        source: LightSource::DEFAULT,
    };
    let lights = vec![light];
    let layer = LayerId::FOURTH;
    EditCommand::AddLights { layer, lights }.apply(map)?;
    Ok(())
}

/// Um salão com uma parede de porta aberta e uma luz, pelos comandos.
fn a_room() -> Result<MapDocument, Box<dyn Error>> {
    let mut map = MapDocument::new(DocumentName::new("Cripta do Rei Afogado")?);
    add_floor(&mut map)?;
    add_wall(&mut map)?;
    add_light(&mut map)?;
    Ok(map)
}

fn exported(map: &MapDocument) -> Result<Value, Box<dyn Error>> {
    let options = ExportOptions {
        format: ImageFormat::Png,
        pixels_per_cell: PixelsPerCell::DEFAULT,
        layers: vec![LayerId::FIRST, LayerId::SECOND, LayerId::FOURTH],
        grid: true,
        lighting: true,
        token_layers: Vec::new(),
        area: AreaChoice::Content,
    };
    let mut file = Vec::new();
    export_lorkarium(map, &options, &NoImages, &mut Unattended, &mut file)?;
    Ok(serde_json::from_slice(&file)?)
}

#[test]
fn exported_file_has_the_fields_of_the_contract_example() -> Outcome {
    let made = exported(&a_room()?)?;
    let example: Value = serde_json::from_str(EXAMPLE)?;
    assert_eq!(keys(&made), keys(&example));
    for part in ["grid", "background"] {
        assert_eq!(keys(&made[part]), keys(&example[part]), "{part}");
    }
    for list in ["walls", "lights"] {
        assert_eq!(keys(&made[list][0]), keys(&example[list][0]), "{list}");
    }
    for part in ["format", "formatVersion", "name"] {
        assert_eq!(made[part], example[part], "{part}");
    }
    assert_eq!(made["walls"][2]["kind"], "door");
    assert_eq!(made["walls"][2]["doorState"], "open");
    Ok(())
}
