//! Distância de um ponto a uma linha de segmentos, aberta ou fechada.

use super::WorldPoint;

/// Distância do ponto à linha aberta que liga os `points` na ordem, em células.
/// Um ponto só é ele mesmo; sem nenhum, `f32::INFINITY`.
pub(crate) fn distance_to_polyline(points: &[WorldPoint], point: WorldPoint) -> f32 {
    let lone = points.first().filter(|_| points.len() == 1);
    let segments = points.windows(2).map(|pair| (pair[0], pair[1]));
    segments
        .chain(lone.map(|&only| (only, only)))
        .map(|(start, end)| distance_to_segment(start, end, point))
        .fold(f32::INFINITY, f32::min)
}

/// Como [`distance_to_polyline`], mais o segmento do último ponto ao primeiro
/// (o contorno de um polígono).
pub(crate) fn distance_to_ring(points: &[WorldPoint], point: WorldPoint) -> f32 {
    let closing = match (points.last(), points.first()) {
        (Some(&last), Some(&first)) => distance_to_segment(last, first, point),
        _ => f32::INFINITY,
    };
    distance_to_polyline(points, point).min(closing)
}

/// Distância ao segmento; de comprimento 0, é a distância ao ponto.
fn distance_to_segment(start: WorldPoint, end: WorldPoint, point: WorldPoint) -> f32 {
    let (dx, dy) = (end.x() - start.x(), end.y() - start.y());
    let (px, py) = (point.x() - start.x(), point.y() - start.y());
    let length_squared = dx * dx + dy * dy;
    let along = if length_squared > 0.0 {
        ((px * dx + py * dy) / length_squared).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (px - dx * along).hypot(py - dy * along)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(x: f32, y: f32) -> WorldPoint {
        WorldPoint::new(x, y).unwrap()
    }

    #[test]
    fn polyline_distance_is_to_the_nearest_segment_not_to_its_line() {
        let elbow = [point(0.0, 0.0), point(4.0, 0.0), point(4.0, 4.0)];
        assert_eq!(distance_to_polyline(&elbow, point(2.0, 1.5)), 1.5);
        assert_eq!(distance_to_polyline(&elbow, point(5.0, 2.0)), 1.0);
        assert_eq!(distance_to_polyline(&elbow, point(-3.0, -4.0)), 5.0);
    }

    #[test]
    fn polyline_of_one_point_or_of_a_repeated_point_measures_to_it() {
        let dot = [point(1.0, 1.0)];
        assert_eq!(distance_to_polyline(&dot, point(4.0, 5.0)), 5.0);
        let still = [point(1.0, 1.0), point(1.0, 1.0)];
        assert_eq!(distance_to_polyline(&still, point(4.0, 5.0)), 5.0);
    }

    #[test]
    fn polyline_without_points_is_infinitely_far() {
        assert_eq!(distance_to_polyline(&[], point(0.0, 0.0)), f32::INFINITY);
        assert_eq!(distance_to_ring(&[], point(0.0, 0.0)), f32::INFINITY);
    }

    #[test]
    fn ring_distance_counts_the_closing_segment() {
        let corner = [point(0.0, 0.0), point(4.0, 0.0), point(4.0, 4.0)];
        let beside_the_diagonal = point(1.0, 3.0);
        assert_eq!(distance_to_polyline(&corner, beside_the_diagonal), 3.0);
        let to_diagonal = distance_to_ring(&corner, beside_the_diagonal);
        assert!((to_diagonal - std::f32::consts::SQRT_2).abs() < 1e-5);
    }
}
