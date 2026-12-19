//! O chão pintado da cena de carga: traços de pincel (metade suave), células e
//! recortes de borracha, com cor e textura, num documento só dele para o
//! viewport desenhar por baixo dos objetos.

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{
    AreaFill, BrushPath, BrushWidth, CellSet, DocumentName, FloorGeometry, LayerId, MapDocument,
    Paint, Rotation, ShapeId, Softness, TextureId, TextureOffset, TextureRef, TextureScale,
};
use daidalos_core::geometry::{CellCoord, WorldPoint};
use uuid::Uuid;

use super::{ParkMiller, STRESS_SCENE_CELLS};
use crate::services::{PackTexture, TexturePack};

const STROKES: usize = 300;
const CELL_PATCHES: usize = 100;
/// Um trecho de células a cada tantos itens: 3 traços, 1 trecho.
const PATCH_EVERY: usize = (STROKES + CELL_PATCHES) / CELL_PATCHES;
/// 5 × 8: os 100 trechos somam 4.000 células.
const PATCH_COLUMNS: i32 = 5;
const PATCH_ROWS: i32 = 8;
/// O primeiro e o último de cada oito itens levam recorte: 50 traços e 50
/// trechos.
const ERASE_PERIOD: usize = 8;

const STROKE_POINTS: usize = 40;
/// A direção do traço muda a cada tantos pontos.
const HEADING_POINTS: usize = 10;
/// Os pontos dos traços caem numa grade de quarto de célula.
const QUARTERS: i32 = 4;
const SOFT: f32 = 0.6;

/// O documento só com o chão pintado.
#[expect(
    clippy::expect_used,
    reason = "nome fixo e ids novos na camada de chão do mapa novo"
)]
pub(super) fn painted_floor(random: &mut ParkMiller) -> MapDocument {
    let mut map = MapDocument::new(DocumentName::new("Chão pintado").expect("valid name"));
    for index in 0..STROKES + CELL_PATCHES {
        let command = EditCommand::AddShape {
            layer: LayerId::FIRST,
            shape: painted_item(random, index),
        };
        command.apply(&mut map).expect("the floor takes the item");
    }
    map
}

fn painted_item(random: &mut ParkMiller, index: usize) -> AreaFill {
    let patch = index % PATCH_EVERY == PATCH_EVERY - 1;
    let (geometry, centre) = if patch {
        cell_patch(random)
    } else {
        brush_stroke(random, index - index / PATCH_EVERY)
    };
    let id = ShapeId::from_uuid(Uuid::from_u128(item_number(index)));
    let item = AreaFill::new(id, geometry, Some(paint(index)), None);
    let erased = index.is_multiple_of(ERASE_PERIOD) || index % ERASE_PERIOD == ERASE_PERIOD - 1;
    if erased {
        return item.erased(erasure(centre, index));
    }
    item
}

#[expect(clippy::expect_used, reason = "o índice é menor que 400")]
fn item_number(index: usize) -> u128 {
    u128::try_from(index).expect("index fits")
}

/// Um trecho de células e o ponto do meio dele, em quartos de célula.
#[expect(clippy::expect_used, reason = "5 × 8 células distintas")]
fn cell_patch(random: &mut ParkMiller) -> (FloorGeometry, (i32, i32)) {
    let side = STRESS_SCENE_CELLS.unsigned_abs();
    let x = random.span(0, side - PATCH_COLUMNS.unsigned_abs());
    let y = random.span(0, side - PATCH_ROWS.unsigned_abs());
    let cells = (0..PATCH_ROWS)
        .flat_map(|row| (0..PATCH_COLUMNS).map(move |column| (x + column, y + row)))
        .map(|(x, y)| CellCoord::new(x, y))
        .collect();
    let centre = (
        (x + PATCH_COLUMNS / 2) * QUARTERS,
        (y + PATCH_ROWS / 2) * QUARTERS,
    );
    let set = CellSet::new(cells).expect("distinct cells");
    (FloorGeometry::Cells(set), centre)
}

/// Um traço de passeio aleatório, de 1 a 4 células de largura; os de número
/// 0 e 1 de cada quatro são suaves.
#[expect(
    clippy::expect_used,
    reason = "40 pontos, largura 1..=4 e desfoque 0 ou 0,6 sempre valem"
)]
fn brush_stroke(random: &mut ParkMiller, ordinal: usize) -> (FloorGeometry, (i32, i32)) {
    let last = STRESS_SCENE_CELLS * QUARTERS;
    let start = random.cell();
    let mut at = (start.x() * QUARTERS, start.y() * QUARTERS);
    let mut heading = (0, 0);
    let mut quarters = Vec::with_capacity(STROKE_POINTS);
    for step in 0..STROKE_POINTS {
        if step % HEADING_POINTS == 0 {
            heading = (random.span(0, 5) - 2, random.span(0, 5) - 2);
        }
        quarters.push(at);
        at = (
            (at.0 + heading.0).clamp(0, last),
            (at.1 + heading.1).clamp(0, last),
        );
    }
    let width = u8::try_from(1 + random.below(4)).expect("1..=4");
    let softness = if ordinal % 4 < 2 { SOFT } else { 0.0 };
    let centre = quarters[STROKE_POINTS / 2];
    let path = BrushPath::new(
        quarters.into_iter().map(point).collect(),
        BrushWidth::new(f32::from(width)).expect("in range"),
        Softness::new(softness).expect("in range"),
    )
    .expect("40 points");
    (FloorGeometry::Brush(path), centre)
}

/// Um recorte de 4 células na horizontal pelo meio do item, metade suave.
#[expect(clippy::expect_used, reason = "9 pontos e largura 1 sempre valem")]
fn erasure(centre: (i32, i32), index: usize) -> BrushPath {
    let points = (-4..=4)
        .map(|step| point((centre.0 + step * 2, centre.1)))
        .collect();
    let softness = if index.is_multiple_of(ERASE_PERIOD) {
        SOFT
    } else {
        0.0
    };
    BrushPath::new(
        points,
        BrushWidth::new(1.0).expect("in range"),
        Softness::new(softness).expect("in range"),
    )
    .expect("9 points")
}

#[expect(clippy::expect_used, reason = "quartos de um mapa de 200 são finitos")]
fn point((x, y): (i32, i32)) -> WorldPoint {
    let cells = |quarters: i32| {
        f32::from(i16::try_from(quarters).expect("within the map")) / f32::from(4_u8)
    };
    WorldPoint::new(cells(x), cells(y)).expect("finite")
}

/// As texturas do pacote em rodízio; um item em cada três é de cor lisa.
fn paint(index: usize) -> Paint {
    let pack = TexturePack::all();
    let texture = &pack[index % pack.len()];
    if index.is_multiple_of(3) {
        return Paint::Solid(texture.fallback);
    }
    textured(texture)
}

#[expect(clippy::expect_used, reason = "ids do catálogo sempre valem")]
fn textured(texture: &PackTexture) -> Paint {
    Paint::Texture {
        texture: TextureRef::Builtin {
            id: TextureId::new(texture.id).expect("catalog id"),
        },
        scale: TextureScale::DEFAULT,
        fallback: texture.fallback,
        rotation: Rotation::default(),
        offset: TextureOffset::default(),
    }
}
