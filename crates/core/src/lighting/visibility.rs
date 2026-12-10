use std::f32::consts::TAU;

use super::LightBlockers;
use crate::document::{LightRadius, WallSegment};
use crate::geometry::WorldPoint;

/// Quanto cada raio se afasta do vértice, em radianos.
const SIDE_STEP: f32 = 1e-5;
const ON_LINE: f32 = 1e-4;
const SAME_POINT: f32 = 2e-3;

/// O polígono que uma luz em `origin` ilumina, dentro do quadrado de lado
/// `2 × radius`, com os vértices em ordem angular. A queda circular da força é
/// de quem desenha. Parede que passa pela própria origem é ignorada.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::LightRadius;
/// use daidalos_core::geometry::WorldPoint;
/// use daidalos_core::lighting::{LightBlockers, visibility_polygon};
///
/// let origin = WorldPoint::new(0.0, 0.0)?;
/// let lit = visibility_polygon(origin, LightRadius::new(4.0)?, &LightBlockers::default());
/// assert_eq!(lit.len(), 4);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[must_use]
pub fn visibility_polygon(
    origin: WorldPoint,
    radius: LightRadius,
    blockers: &LightBlockers,
) -> Vec<WorldPoint> {
    let reach = radius.get();
    let mut edges = square_edges(reach);
    let blocking = blockers.segments_around(origin);
    edges.extend(
        blocking
            .iter()
            .map(|segment| Edge::around(origin, *segment))
            .filter(|edge| edge.touches_square(reach) && !edge.holds_origin()),
    );
    let hits = ray_angles(&edges)
        .into_iter()
        .filter_map(|angle| nearest_hit(angle, &edges));
    without_repeats(hits.collect())
        .into_iter()
        .map(|(x, y)| origin.offset(x, y).unwrap_or(origin))
        .collect()
}

/// Segmento no referencial da luz (a origem é o zero), o que mantém a precisão
/// longe do zero do mundo.
#[derive(Debug, Clone, Copy)]
struct Edge {
    start: (f32, f32),
    along: (f32, f32),
}

impl Edge {
    fn between(start: (f32, f32), end: (f32, f32)) -> Self {
        Self {
            start,
            along: (end.0 - start.0, end.1 - start.1),
        }
    }

    fn around(origin: WorldPoint, segment: WallSegment) -> Self {
        let local = |at: WorldPoint| (at.x() - origin.x(), at.y() - origin.y());
        Self::between(local(segment.start), local(segment.end))
    }

    fn at(self, fraction: f32) -> (f32, f32) {
        (
            self.start.0 + self.along.0 * fraction,
            self.start.1 + self.along.1 * fraction,
        )
    }

    fn touches_square(self, reach: f32) -> bool {
        let end = self.at(1.0);
        let overlaps = |a: f32, b: f32| a.min(b) <= reach && a.max(b) >= -reach;
        overlaps(self.start.0, end.0) && overlaps(self.start.1, end.1)
    }

    fn holds_origin(self) -> bool {
        let squared = dot(self.along, self.along);
        let fraction = (-dot(self.start, self.along) / squared).clamp(0.0, 1.0);
        let (x, y) = self.at(fraction);
        x.hypot(y) <= ON_LINE
    }

    /// `(distância no raio, fração neste segmento)` de onde as retas se cruzam;
    /// `None` quando são paralelas.
    fn crossing(self, from: (f32, f32), direction: (f32, f32)) -> Option<(f32, f32)> {
        let denominator = cross(direction, self.along);
        if denominator.abs() <= f32::EPSILON {
            return None;
        }
        let gap = (self.start.0 - from.0, self.start.1 - from.1);
        Some((
            cross(gap, self.along) / denominator,
            cross(gap, direction) / denominator,
        ))
    }
}

fn dot(a: (f32, f32), b: (f32, f32)) -> f32 {
    a.0 * b.0 + a.1 * b.1
}

fn cross(a: (f32, f32), b: (f32, f32)) -> f32 {
    a.0 * b.1 - a.1 * b.0
}

/// Sem folga nas pontas: maior que `SIDE_STEP`, ela engoliria o raio que passa
/// rente ao vértice.
fn within_segment(fraction: f32) -> bool {
    (0.0..=1.0).contains(&fraction)
}

fn square_edges(reach: f32) -> Vec<Edge> {
    let corners = [
        (-reach, -reach),
        (reach, -reach),
        (reach, reach),
        (-reach, reach),
    ];
    [0, 1, 2, 3]
        .map(|side| Edge::between(corners[side], corners[(side + 1) % 4]))
        .to_vec()
}

/// Um raio de cada lado de todo vértice e cruzamento, em ordem angular.
fn ray_angles(edges: &[Edge]) -> Vec<f32> {
    let mut corners: Vec<(f32, f32)> = edges
        .iter()
        .flat_map(|edge| [edge.at(0.0), edge.at(1.0)])
        .collect();
    for (index, edge) in edges.iter().enumerate() {
        corners.extend(
            edges[index + 1..]
                .iter()
                .filter_map(|other| meeting(*edge, *other)),
        );
    }
    let mut angles: Vec<f32> = corners
        .into_iter()
        .map(|(x, y)| y.atan2(x))
        .flat_map(|angle| [angle - SIDE_STEP, angle + SIDE_STEP])
        .map(|angle| angle.rem_euclid(TAU))
        .collect();
    angles.sort_by(f32::total_cmp);
    angles.dedup_by(|a, b| (*a - *b).abs() < SIDE_STEP / 4.0);
    angles
}

fn meeting(first: Edge, second: Edge) -> Option<(f32, f32)> {
    let (along_first, along_second) = second.crossing(first.start, first.along)?;
    let both = within_segment(along_first) && within_segment(along_second);
    both.then(|| first.at(along_first))
}

fn nearest_hit(angle: f32, edges: &[Edge]) -> Option<(f32, f32)> {
    let direction = (angle.cos(), angle.sin());
    let distance = edges
        .iter()
        .filter_map(|edge| edge.crossing((0.0, 0.0), direction))
        .filter(|&(distance, fraction)| distance > 0.0 && within_segment(fraction))
        .map(|(distance, _)| distance)
        .min_by(f32::total_cmp)?;
    Some((direction.0 * distance, direction.1 * distance))
}

/// Os dois raios de um vértice caem quase no mesmo ponto quando não há sombra.
fn without_repeats(mut points: Vec<(f32, f32)>) -> Vec<(f32, f32)> {
    let same = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).hypot(a.1 - b.1) < SAME_POINT;
    points.dedup_by(|a, b| same(*a, *b));
    if points.len() > 1 && same(points[0], points[points.len() - 1]) {
        points.pop();
    }
    points
}

#[cfg(test)]
mod tests;
