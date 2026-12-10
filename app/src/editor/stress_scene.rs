//! A cena de carga do spike do SVG (spec §3 e §9): 200×200 células, 3.000
//! objetos do set inicial e 300 paredes sintéticas. É gerada por uma semente recebida por
//! parâmetro com um PRNG próprio (sem crate de RNG): a mesma semente dá a
//! mesma cena, e a medição se repete.

use daidalos_core::document::{
    Color, ObjectAssetId, ObjectId, ObjectRef, ObjectScale, PlacedObject, Rotation,
};
use daidalos_core::geometry::{CellCoord, WorldPoint};
use uuid::Uuid;

use crate::services::{ObjectPack, PackObject};

/// Lado do mapa da cena de carga, em células.
pub const STRESS_SCENE_CELLS: i32 = 200;
/// Quantos objetos a cena tem.
pub const STRESS_SCENE_OBJECTS: usize = 3_000;
/// Quantas paredes a cena tem.
pub const STRESS_SCENE_WALLS: usize = 300;
/// A semente da cena que a flag `--stress-scene` abre (a do mockup).
pub const STRESS_SCENE_SEED: u32 = 7;

/// A cor das paredes sintéticas.
pub const STRESS_WALL_COLOR: Color = Color::rgb(0x2b, 0x26, 0x22);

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
}

impl StressScene {
    /// Gera a cena da semente `seed`.
    #[must_use]
    pub fn generate(seed: u32) -> Self {
        let mut random = ParkMiller::new(seed);
        let objects = ObjectPack::all()
            .iter()
            .cycle()
            .take(STRESS_SCENE_OBJECTS)
            .enumerate()
            .map(|(index, asset)| pack_object(index, asset, random.cell()))
            .collect();
        let walls = (0..STRESS_SCENE_WALLS)
            .map(|_| random_wall(&mut random))
            .collect();
        Self { objects, walls }
    }

    /// Os objetos, na ordem em que foram gerados.
    #[must_use]
    pub fn objects(&self) -> &[PlacedObject] {
        &self.objects
    }

    /// As paredes, na ordem em que foram geradas.
    #[must_use]
    pub fn walls(&self) -> &[StressWall] {
        &self.walls
    }
}

/// O objeto `index` da cena: a imagem do set no centro da célula `cell`.
#[expect(
    clippy::expect_used,
    reason = "ids do catálogo, célula em 0..200 e giro em 0..360 sempre valem"
)]
fn pack_object(index: usize, asset: &PackObject, cell: CellCoord) -> PlacedObject {
    let centre = |edge: i32| f32::from(u8::try_from(edge).expect("cell in 0..200")) + 0.5;
    let degrees = u16::try_from(index * OBJECT_TURN_STEP_DEGREES % 360).expect("below 360");
    PlacedObject {
        id: ObjectId::from_uuid(Uuid::from_u128(u128::try_from(index).expect("index fits"))),
        asset: ObjectRef::Builtin {
            id: ObjectAssetId::new(asset.id).expect("catalog id"),
        },
        position: WorldPoint::new(centre(cell.x()), centre(cell.y())).expect("finite"),
        size: asset.size(),
        rotation: Rotation::new(f32::from(degrees)).expect("finite"),
        scale: ObjectScale::DEFAULT,
        flip_x: false,
        flip_y: false,
        light: None,
        blocks_light: false,
    }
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
mod tests {
    use super::*;

    fn inside_map(cell: CellCoord, last: i32) -> bool {
        (0..=last).contains(&cell.x()) && (0..=last).contains(&cell.y())
    }

    #[test]
    fn seed_7_has_the_spec_sizes() {
        let scene = StressScene::generate(7);
        assert_eq!(scene.objects().len(), 3_000);
        assert_eq!(scene.walls().len(), 300);
    }

    #[test]
    fn every_object_is_centred_on_a_cell_of_the_200_by_200_map() {
        let scene = StressScene::generate(7);
        let on_a_cell_centre =
            |value: f32| (0.5..200.0).contains(&value) && (value.fract() - 0.5).abs() < 1e-6;
        let outside: Vec<_> = scene
            .objects()
            .iter()
            .map(|object| object.position)
            .filter(|at| !(on_a_cell_centre(at.x()) && on_a_cell_centre(at.y())))
            .collect();
        assert!(outside.is_empty(), "{outside:?}");
    }

    #[test]
    fn objects_are_the_whole_pack_at_the_pack_sizes() {
        let scene = StressScene::generate(7);
        let mut used = std::collections::HashSet::new();
        for object in scene.objects() {
            let in_pack = match &object.asset {
                ObjectRef::Builtin { id } => ObjectPack::find_id(id),
                ObjectRef::Upload { .. } => None,
            }
            .expect("object of the pack");
            assert_eq!(object.size, in_pack.size(), "{}", in_pack.id);
            used.insert(in_pack.id);
        }
        assert_eq!(used.len(), ObjectPack::all().len());
    }

    #[test]
    fn object_ids_are_unique() {
        let scene = StressScene::generate(7);
        let ids: std::collections::HashSet<_> =
            scene.objects().iter().map(|object| object.id).collect();
        assert_eq!(ids.len(), 3_000);
    }

    #[test]
    fn every_wall_corner_is_on_the_map() {
        let scene = StressScene::generate(7);
        let outside: Vec<_> = scene
            .walls()
            .iter()
            .filter(|wall| {
                !wall
                    .corners
                    .iter()
                    .all(|&corner| inside_map(corner, STRESS_SCENE_CELLS))
            })
            .collect();
        assert!(outside.is_empty(), "{outside:?}");
    }

    #[test]
    fn every_wall_has_2_to_4_corners() {
        let scene = StressScene::generate(7);
        let counts: Vec<usize> = scene
            .walls()
            .iter()
            .map(|wall| wall.corners.len())
            .collect();
        assert!(
            counts.iter().all(|count| (2..=4).contains(count)),
            "{counts:?}"
        );
        assert!(counts.contains(&2) && counts.contains(&4), "{counts:?}");
    }

    #[test]
    fn every_wall_segment_is_orthogonal() {
        let scene = StressScene::generate(7);
        for wall in scene.walls() {
            for pair in wall.corners.windows(2) {
                let (from, to) = (pair[0], pair[1]);
                assert!(from.x() == to.x() || from.y() == to.y(), "{wall:?}");
                assert_ne!(from, to, "{wall:?}");
            }
        }
    }

    #[test]
    fn same_seed_gives_the_same_scene() {
        assert_eq!(StressScene::generate(7), StressScene::generate(7));
    }

    #[test]
    fn different_seeds_give_different_scenes() {
        assert_ne!(StressScene::generate(7), StressScene::generate(8));
    }

    #[test]
    fn seed_zero_does_not_stall_the_generator() {
        let scene = StressScene::generate(0);
        let first = scene.objects()[0].position;
        assert!(
            scene
                .objects()
                .iter()
                .any(|object| object.position != first)
        );
    }
}
