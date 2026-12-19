//! A cena de carga do spike do SVG (spec §3 e §9): 200×200 células, 3.000
//! objetos do set inicial, 300 paredes sintéticas, 100 pontos de luz e o chão
//! pintado (300 traços, 4.000 células, 100 recortes). É gerada por uma semente recebida por
//! parâmetro com um PRNG próprio (sem crate de RNG): a mesma semente dá a
//! mesma cena, e a medição se repete.

use std::rc::Rc;

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{
    Color, DocumentName, LayerId, LightId, LightSource, LightingSettings, MapDocument,
    ObjectAssetId, ObjectId, ObjectRef, ObjectScale, Paint, PlacedObject, PointLight, Rotation,
    Tint, TintStrength, Wall, WallId, WallThickness,
};
use daidalos_core::geometry::{CellCoord, WorldPoint};
use uuid::Uuid;

use crate::services::{ObjectPack, PackObject};

mod painting;

/// Lado do mapa da cena de carga, em células.
pub const STRESS_SCENE_CELLS: i32 = 200;
/// Quantos objetos a cena tem.
pub const STRESS_SCENE_OBJECTS: usize = 3_000;
/// Quantas paredes a cena tem.
pub const STRESS_SCENE_WALLS: usize = 300;
/// Quantos pontos de luz a cena tem.
pub const STRESS_SCENE_LIGHTS: usize = 100;
/// A semente da cena que a flag `--stress-scene` abre (a do mockup).
pub const STRESS_SCENE_SEED: u32 = 7;

/// A cor das paredes sintéticas.
pub const STRESS_WALL_COLOR: Color = Color::rgb(0x2b, 0x26, 0x22);

/// As tintas dos objetos tingidos.
const STRESS_TINT_COLORS: [Color; 4] = [
    Color::rgb(0xc0, 0x39, 0x2b),
    Color::rgb(0x4a, 0x7f, 0xd0),
    Color::rgb(0x3f, 0x8f, 0x4e),
    Color::rgb(0xd4, 0xa0, 0x17),
];
/// Passo de parede: de 2 a 6 células.
const WALL_STEP_MIN: u32 = 2;
const WALL_STEP_SPREAD: u32 = 5;
/// Trechos de parede: de 1 a 3 (de 2 a 4 pontos).
const WALL_SEGMENTS_SPREAD: u32 = 3;
/// O giro anda 37° por objeto: varia sem gastar sorteio, e as paredes ficam
/// as mesmas do spike.
const OBJECT_TURN_STEP_DEGREES: usize = 37;

/// Uma parede sintética: polilinha ortogonal pelos cantos de célula.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StressWall {
    /// Os cantos de célula, de 2 a 4, em ordem.
    pub corners: Vec<CellCoord>,
}

/// A cena de carga inteira.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::stress_scene::StressScene;
///
/// let scene = StressScene::generate(7);
/// assert_eq!((scene.objects().len(), scene.walls().len()), (3_000, 300));
/// assert_eq!(scene, StressScene::generate(7));
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct StressScene {
    objects: Vec<PlacedObject>,
    walls: Vec<StressWall>,
    lit: Rc<MapDocument>,
    painted: Rc<MapDocument>,
}

impl StressScene {
    /// Gera a cena da semente `seed`.
    #[must_use]
    pub fn generate(seed: u32) -> Self {
        let mut random = ParkMiller::new(seed);
        let objects: Vec<_> = ObjectPack::all()
            .iter()
            .cycle()
            .take(STRESS_SCENE_OBJECTS)
            .enumerate()
            .map(|(index, asset)| pack_object(index, asset, random.cell()))
            .collect();
        let walls: Vec<_> = (0..STRESS_SCENE_WALLS)
            .map(|_| random_wall(&mut random))
            .collect();
        // Sorteadas por último: objetos e paredes continuam os do spike.
        let lights = pack_lights(&mut random);
        let lit = Rc::new(lit_document(&objects, &walls, lights));
        let painted = Rc::new(painting::painted_floor(&mut random));
        Self {
            objects,
            walls,
            lit,
            painted,
        }
    }

    /// Os objetos, na ordem em que foram gerados.
    #[must_use]
    pub fn objects(&self) -> &[PlacedObject] {
        &self.objects
    }

    /// A cena como documento com a iluminação ligada: as luzes e, para as
    /// sombras, as paredes e os objetos. É dele que sai o mapa de luz.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::stress_scene::StressScene;
    ///
    /// assert!(StressScene::generate(7).lit_document().lighting().enabled);
    /// ```
    #[must_use]
    pub fn lit_document(&self) -> Rc<MapDocument> {
        Rc::clone(&self.lit)
    }

    /// O chão pintado, num documento à parte: o viewport o desenha por baixo
    /// dos objetos, pelo mesmo caminho de um mapa aberto.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::stress_scene::StressScene;
    /// use daidalos_core::document::LayerId;
    ///
    /// let painted = StressScene::generate(7).painted_document();
    /// let floor = painted.layer(LayerId::FIRST).expect("floor layer");
    /// assert_eq!(floor.shapes().len(), 400);
    /// ```
    #[must_use]
    pub fn painted_document(&self) -> Rc<MapDocument> {
        Rc::clone(&self.painted)
    }

    /// As paredes, na ordem em que foram geradas.
    #[must_use]
    pub fn walls(&self) -> &[StressWall] {
        &self.walls
    }
}

/// 1 em cada 10 objetos tingido, com 4 tintas em rodízio, para medir o custo
/// do filtro.
#[expect(clippy::expect_used, reason = "0,6 está em 0,01..=1,0")]
fn stress_tint(index: usize) -> Option<Tint> {
    if !index.is_multiple_of(10) {
        return None;
    }
    let strength = TintStrength::new(0.6).expect("in range");
    let color = STRESS_TINT_COLORS[index / 10 % STRESS_TINT_COLORS.len()];
    Some(Tint { color, strength })
}

/// O objeto `index` da cena: a imagem do set no centro da célula `cell`.
#[expect(
    clippy::expect_used,
    reason = "ids do catálogo, célula em 0..200 e giro em 0..360 sempre valem"
)]
fn pack_object(index: usize, asset: &PackObject, cell: CellCoord) -> PlacedObject {
    let degrees = u16::try_from(index * OBJECT_TURN_STEP_DEGREES % 360).expect("below 360");
    PlacedObject {
        id: ObjectId::from_uuid(Uuid::from_u128(u128::try_from(index).expect("index fits"))),
        asset: ObjectRef::Builtin {
            id: ObjectAssetId::new(asset.id).expect("catalog id"),
        },
        position: cell_centre(cell),
        size: asset.size(),
        rotation: Rotation::new(f32::from(degrees)).expect("finite"),
        scale: ObjectScale::DEFAULT,
        flip_x: false,
        flip_y: false,
        light: None,
        blocks_light: asset.blocks_light(),
        tint: stress_tint(index),
        group: None,
    }
}

/// Os pontos de luz, em centros de célula, com as luzes do catálogo (as dos
/// objetos que nascem acesos) em rodízio.
#[expect(
    clippy::expect_used,
    reason = "célula em 0..200 e índice abaixo de 100 sempre valem"
)]
fn pack_lights(random: &mut ParkMiller) -> Vec<PointLight> {
    let sources: Vec<LightSource> = ObjectPack::all()
        .iter()
        .filter_map(PackObject::light)
        .collect();
    sources
        .iter()
        .cycle()
        .take(STRESS_SCENE_LIGHTS)
        .enumerate()
        .map(|(index, &source)| PointLight {
            id: LightId::from_uuid(Uuid::from_u128(u128::try_from(index).expect("index fits"))),
            position: cell_centre(random.cell()),
            source,
        })
        .collect()
}

#[expect(clippy::expect_used, reason = "célula em 0..=200 é finita")]
fn cell_centre(cell: CellCoord) -> WorldPoint {
    let centre = |edge: i32| f32::from(u8::try_from(edge).expect("cell in 0..200")) + 0.5;
    WorldPoint::new(centre(cell.x()), centre(cell.y())).expect("finite")
}

#[expect(
    clippy::expect_used,
    reason = "nome, ids novos e camadas do mapa novo: nenhum comando recusa"
)]
fn lit_document(
    objects: &[PlacedObject],
    walls: &[StressWall],
    lights: Vec<PointLight>,
) -> MapDocument {
    let mut map = MapDocument::new(DocumentName::new("Cena de carga").expect("valid name"));
    let settings = LightingSettings {
        enabled: true,
        ..LightingSettings::default()
    };
    let walls = walls.iter().enumerate().map(|(index, wall)| {
        let layer = LayerId::SECOND;
        EditCommand::AddWall {
            layer,
            wall: document_wall(index, wall),
        }
    });
    let rest = [
        EditCommand::SetLighting { settings },
        EditCommand::AddObjects {
            layer: LayerId::THIRD,
            objects: objects.to_vec(),
        },
        EditCommand::AddLights {
            layer: LayerId::FOURTH,
            lights,
        },
    ];
    for command in walls.chain(rest) {
        command
            .apply(&mut map)
            .expect("the new map takes the scene");
    }
    map
}

#[expect(
    clippy::expect_used,
    reason = "2 a 4 cantos distintos em sequência fazem uma parede válida"
)]
fn document_wall(index: usize, wall: &StressWall) -> Wall {
    let points = wall.corners.iter().map(|corner| {
        let edge = |value: i32| f32::from(u8::try_from(value).expect("corner in 0..=200"));
        WorldPoint::new(edge(corner.x()), edge(corner.y())).expect("finite")
    });
    Wall::new(
        WallId::from_uuid(Uuid::from_u128(u128::try_from(index).expect("index fits"))),
        points.collect(),
        false,
        WallThickness::new(0.25).expect("in range"),
        Paint::Solid(STRESS_WALL_COLOR),
        Vec::new(),
    )
    .expect("valid wall")
}

/// Uma parede de 1 a 3 trechos, cada um de 2 a 6 células, sempre dentro do
/// mapa: o passo que sairia pela borda volta para o outro lado.
fn random_wall(random: &mut ParkMiller) -> StressWall {
    let mut corner = random.cell();
    let mut corners = vec![corner];
    for _ in 0..=random.below(WALL_SEGMENTS_SPREAD) {
        let step = random.span(WALL_STEP_MIN, WALL_STEP_SPREAD);
        corner = if random.below(2) == 0 {
            CellCoord::new(step_inside(corner.x(), step), corner.y())
        } else {
            CellCoord::new(corner.x(), step_inside(corner.y(), step))
        };
        corners.push(corner);
    }
    StressWall { corners }
}

fn step_inside(from: i32, step: i32) -> i32 {
    if from + step <= STRESS_SCENE_CELLS {
        return from + step;
    }
    from - step
}

/// O gerador de Park e Miller (multiplicador 16807, módulo 2³¹ − 1), o mesmo
/// do mockup: simples, determinístico e bom o bastante para espalhar formas.
struct ParkMiller {
    state: u64,
}

impl ParkMiller {
    const MODULUS: u64 = 2_147_483_647;
    const MULTIPLIER: u64 = 16_807;

    /// Estado em `1..MODULUS`: o zero prenderia o gerador.
    fn new(seed: u32) -> Self {
        Self {
            state: u64::from(seed) % (Self::MODULUS - 1) + 1,
        }
    }

    /// Um número em `0..bound` (`bound` > 0).
    fn below(&mut self, bound: u32) -> u32 {
        self.state = self.state * Self::MULTIPLIER % Self::MODULUS;
        let drawn = self.state % u64::from(bound.max(1));
        // `drawn < bound`, que é um u32.
        u32::try_from(drawn).unwrap_or(0)
    }

    /// Um número em `min..min + spread`, como `i32`.
    fn span(&mut self, min: u32, spread: u32) -> i32 {
        i32::try_from(min + self.below(spread)).unwrap_or(0)
    }

    /// Uma célula do mapa, `0..200` nos dois eixos.
    fn cell(&mut self) -> CellCoord {
        let side = STRESS_SCENE_CELLS.unsigned_abs();
        let x = self.span(0, side);
        let y = self.span(0, side);
        CellCoord::new(x, y)
    }
}

#[cfg(test)]
mod tests;
