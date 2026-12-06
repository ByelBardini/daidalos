//! Contas do polígono: área pelo shoelace e ponto dentro pela regra even-odd
//! (a mesma do `fill-rule="evenodd"` do SVG e do `FillRule::EvenOdd` do tiny-skia).

use super::WorldPoint;

/// Cada aresta `(a, b)` do polígono fechado, a última voltando ao primeiro ponto.
fn edges(points: &[WorldPoint]) -> impl Iterator<Item = (WorldPoint, WorldPoint)> + '_ {
    points
        .iter()
        .copied()
        .zip(points.iter().copied().cycle().skip(1))
}

/// Área com sinal (shoelace), em células²: positiva num sentido de giro,
/// negativa no outro; 0 com menos de 3 pontos ou pontos colineares.
pub(super) fn signed_area(points: &[WorldPoint]) -> f32 {
    let doubled: f32 = edges(points)
        .map(|(a, b)| a.x() * b.y() - b.x() * a.y())
        .sum();
    doubled / 2.0
}

/// Se o ponto cai dentro pela paridade: um raio horizontal para a direita que
/// cruza as arestas um número ímpar de vezes está dentro. O miolo de um
/// pentagrama (cruzado duas vezes) fica fora.
pub(super) fn contains_even_odd(points: &[WorldPoint], point: WorldPoint) -> bool {
    let crossings = edges(points)
        .filter(|&(a, b)| ray_crosses(a, b, point))
        .count();
    crossings % 2 == 1
}

/// Se o raio de `point` para a direita cruza a aresta `a → b`. A aresta conta
/// metade aberta em `y` (inclui a ponta de baixo), então vértice não conta dobrado.
fn ray_crosses(a: WorldPoint, b: WorldPoint, point: WorldPoint) -> bool {
    if (a.y() > point.y()) == (b.y() > point.y()) {
        return false;
    }
    let crossing_x = a.x() + (point.y() - a.y()) * (b.x() - a.x()) / (b.y() - a.y());
    point.x() < crossing_x
}

#[cfg(test)]
mod tests {
    use super::*;

    fn points(pairs: &[(f32, f32)]) -> Vec<WorldPoint> {
        pairs
            .iter()
            .map(|&(x, y)| WorldPoint::new(x, y).unwrap())
            .collect()
    }

    fn point(x: f32, y: f32) -> WorldPoint {
        WorldPoint::new(x, y).unwrap()
    }

    /// Vértices do pentágono regular de raio 10 na ordem 0, 2, 4, 1, 3.
    fn pentagram() -> Vec<WorldPoint> {
        points(&[
            (0.0, -10.0),
            (5.88, 8.09),
            (-9.51, -3.09),
            (9.51, -3.09),
            (-5.88, 8.09),
        ])
    }

    #[test]
    fn signed_area_of_a_square_depends_on_the_turn() {
        let square = points(&[(0.0, 0.0), (2.0, 0.0), (2.0, 2.0), (0.0, 2.0)]);
        assert_eq!(signed_area(&square), 4.0);
        let reversed: Vec<_> = square.into_iter().rev().collect();
        assert_eq!(signed_area(&reversed), -4.0);
    }

    #[test]
    fn signed_area_of_collinear_points_is_zero() {
        let line = points(&[(0.0, 0.0), (1.0, 1.0), (3.0, 3.0)]);
        assert_eq!(signed_area(&line), 0.0);
    }

    #[test]
    fn contains_inside_and_outside_a_triangle() {
        let triangle = points(&[(0.0, 0.0), (4.0, 0.0), (0.0, 4.0)]);
        assert!(contains_even_odd(&triangle, point(1.0, 1.0)));
        assert!(!contains_even_odd(&triangle, point(3.0, 3.0)));
        assert!(!contains_even_odd(&triangle, point(-1.0, 1.0)));
    }

    #[test]
    fn pentagram_core_is_outside_and_tips_inside() {
        let star = pentagram();
        assert!(!contains_even_odd(&star, point(0.0, 0.0)));
        assert!(contains_even_odd(&star, point(0.0, -7.0)));
        assert!(contains_even_odd(&star, point(7.5, -2.5)));
    }

    #[test]
    fn ray_through_a_vertex_counts_once() {
        let diamond = points(&[(0.0, -2.0), (2.0, 0.0), (0.0, 2.0), (-2.0, 0.0)]);
        assert!(contains_even_odd(&diamond, point(0.0, 0.0)));
        assert!(!contains_even_odd(&diamond, point(-3.0, 0.0)));
    }
}
