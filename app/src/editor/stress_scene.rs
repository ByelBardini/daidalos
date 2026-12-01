//! A cena de carga do spike do SVG (spec §3 e §9): 200×200 células, 3.000
//! objetos e 300 paredes sintéticos. É gerada por uma semente recebida por
//! parâmetro com um PRNG próprio (sem crate de RNG): a mesma semente dá a
//! mesma cena, e a medição se repete.

use daidalos_core::document::Color;
use daidalos_core::geometry::CellCoord;

/// Lado do mapa da cena de carga, em células.
pub const STRESS_SCENE_CELLS: i32 = 200;
/// Quantos objetos a cena tem.
pub const STRESS_SCENE_OBJECTS: usize = 3_000;
/// Quantas paredes a cena tem.
pub const STRESS_SCENE_WALLS: usize = 300;
/// A semente da cena que a flag `--stress-scene` abre (a do mockup).
pub const STRESS_SCENE_SEED: u32 = 7;

/// As cores dos objetos sintéticos, na ordem do mockup `#moldura-carga`.
pub const STRESS_OBJECT_COLORS: [Color; 4] = [
    Color::rgb(0x6f, 0x5b, 0x3e),
    Color::rgb(0x4d, 0x5a, 0x44),
    Color::rgb(0x7a, 0x6a, 0x55),
    Color::rgb(0x5b, 0x4a, 0x3a),
];
/// A cor das paredes sintéticas.
pub const STRESS_WALL_COLOR: Color = Color::rgb(0x2b, 0x26, 0x22);

/// Passo de parede: de 2 a 6 células.
const WALL_STEP_MIN: u32 = 2;
const WALL_STEP_SPREAD: u32 = 5;
/// Trechos de parede: de 1 a 3 (de 2 a 4 pontos).
const WALL_SEGMENTS_SPREAD: u32 = 3;

/// Um objeto sintético: ocupa uma célula, desenhado como quadrado de 0,7.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StressObject {
    /// A célula que o objeto ocupa.
    pub cell: CellCoord,
    /// A cor de preenchimento.
    pub color: Color,
}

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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StressScene {
    objects: Vec<StressObject>,
    walls: Vec<StressWall>,
}

impl StressScene {
    /// Gera a cena da semente `seed`.
    #[must_use]
    pub fn generate(seed: u32) -> Self {
        let mut random = ParkMiller::new(seed);
        let objects = (0..STRESS_SCENE_OBJECTS)
            .map(|index| StressObject {
                cell: random.cell(),
                color: STRESS_OBJECT_COLORS[index % STRESS_OBJECT_COLORS.len()],
            })
            .collect();
        let walls = (0..STRESS_SCENE_WALLS)
            .map(|_| random_wall(&mut random))
            .collect();
        Self { objects, walls }
    }

    /// Os objetos, na ordem em que foram gerados.
    #[must_use]
    pub fn objects(&self) -> &[StressObject] {
        &self.objects
    }

    /// As paredes, na ordem em que foram geradas.
    #[must_use]
    pub fn walls(&self) -> &[StressWall] {
        &self.walls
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
    fn every_object_sits_in_a_cell_of_the_200_by_200_map() {
        let scene = StressScene::generate(7);
        let outside: Vec<_> = scene
            .objects()
            .iter()
            .filter(|object| !inside_map(object.cell, STRESS_SCENE_CELLS - 1))
            .collect();
        assert!(outside.is_empty(), "{outside:?}");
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
        let first = scene.objects()[0].cell;
        assert!(scene.objects().iter().any(|object| object.cell != first));
    }

    #[test]
    fn objects_cycle_through_the_mockup_colors() {
        let scene = StressScene::generate(7);
        let colors: Vec<Color> = scene.objects()[..5]
            .iter()
            .map(|object| object.color)
            .collect();
        assert_eq!(colors[..4], STRESS_OBJECT_COLORS);
        assert_eq!(colors[4], STRESS_OBJECT_COLORS[0]);
    }
}
