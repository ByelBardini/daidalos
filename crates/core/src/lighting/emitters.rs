//! De onde sai a luz de uma área: uma grade de pontos dentro dela, cujos
//! polígonos de visibilidade somados dão o alcance e as sombras.

use crate::geometry::{ShapeGeometry, WorldPoint};

/// Recuo dos pontos para dentro da caixa, em células: área desenhada rente à
/// parede não pode emitir de cima dela (a parede na origem é ignorada).
const INSET: f32 = 0.15;
/// Pontos por eixo: o custo da visibilidade é por ponto.
const MOST_PER_AXIS: u8 = 6;

/// Os pontos emissores de `geometry`; ao menos um.
pub(super) fn emitter_points(geometry: &ShapeGeometry) -> Vec<WorldPoint> {
    let bounds = geometry.bounds();
    let columns = steps(bounds.width());
    let rows = steps(bounds.height());
    let inside: Vec<WorldPoint> = rows
        .iter()
        .flat_map(|&dy| columns.iter().map(move |&dx| (dx, dy)))
        .filter_map(|(dx, dy)| bounds.min().offset(dx, dy).ok())
        .filter(|&point| geometry.contains(point))
        .collect();
    if inside.is_empty() {
        return vec![bounds.center()];
    }
    inside
}

/// As distâncias da borda da caixa num eixo de `side` células: recuadas nas
/// pontas e a cada ~2 células no meio.
fn steps(side: f32) -> Vec<f32> {
    let inset = INSET.min(side / 4.0);
    let span = side - 2.0 * inset;
    let count = (2..MOST_PER_AXIS)
        .find(|&count| span <= 2.0 * f32::from(count - 1))
        .unwrap_or(MOST_PER_AXIS);
    (0..count)
        .map(|step| inset + span * f32::from(step) / f32::from(count - 1))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::WorldRect;
    use crate::lighting::test_support::point;

    fn rect(width: f32, height: f32) -> ShapeGeometry {
        let corners = WorldRect::from_corners(point(0.0, 0.0), point(width, height));
        ShapeGeometry::rect(corners).unwrap()
    }

    #[test]
    fn points_stay_inside_and_off_the_edges() {
        let points = emitter_points(&rect(4.0, 1.0));
        assert!(points.iter().all(|at| at.x() >= 0.14 && at.x() <= 3.86));
        assert!(points.iter().all(|at| at.y() >= 0.14 && at.y() <= 0.86));
        assert_eq!(points.len(), 6);
    }

    #[test]
    fn a_huge_area_has_a_bounded_number_of_points() {
        assert_eq!(emitter_points(&rect(200.0, 200.0)).len(), 36);
    }

    #[test]
    fn a_sliver_with_no_grid_point_inside_emits_from_its_center() {
        let triangle = vec![point(0.0, 0.0), point(10.0, 7.0), point(10.0, 7.01)];
        let sliver = ShapeGeometry::polygon(triangle).unwrap();
        assert_eq!(emitter_points(&sliver), vec![sliver.bounds().center()]);
    }
}
