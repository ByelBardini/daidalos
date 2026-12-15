//! A geometria do mundo em caminhos do `tiny-skia`, com as coordenadas em
//! pixels da imagem.

use tiny_skia::{LineCap, LineJoin, Path, PathBuilder, Rect, Stroke};

use super::canvas::Projection;
use crate::geometry::{CellCoord, ShapeGeometry, ShapeView, WorldPoint, WorldRect};

/// Limite do bico em junta de miter, o padrão do SVG.
pub(super) const MITER_LIMIT: f32 = 4.0;

/// Retângulo, elipse ou polígono fechado.
pub(super) fn shape_path(shape: &ShapeGeometry, projection: Projection) -> Option<Path> {
    let mut path = PathBuilder::new();
    match shape.view() {
        ShapeView::Rect(rect) => path.push_rect(pixel_box(rect, projection)?),
        ShapeView::Ellipse { center, rx, ry } => {
            let (x, y) = projection.point(center);
            let (rx, ry) = (rx * projection.zoom(), ry * projection.zoom());
            path.push_oval(Rect::from_ltrb(x - rx, y - ry, x + rx, y + ry)?);
        }
        ShapeView::Polygon(points) => {
            polyline(&mut path, points, projection);
            path.close();
        }
    }
    path.finish()
}

/// As células num caminho só: com um por célula, a emenda entre vizinhas
/// apareceria.
pub(super) fn cells_path(cells: &[CellCoord], projection: Projection) -> Option<Path> {
    let mut path = PathBuilder::new();
    for cell in cells {
        path.push_rect(pixel_box(cell.bounds(), projection)?);
    }
    path.finish()
}

/// O contorno centrado na borda de `shape`, para preencher.
pub(super) fn outline_of(shape: &Path, width: f32) -> Option<Path> {
    shape.stroke(&pen(width, LineCap::Butt, LineJoin::Miter), 1.0)
}

/// A área de um traço de pincel de `width` pixels, com pontas e juntas
/// redondas. Um ponto só é uma bolinha.
pub(super) fn brush_outline(
    points: &[WorldPoint],
    width: f32,
    projection: Projection,
) -> Option<Path> {
    let mut path = PathBuilder::new();
    let first = *points.first()?;
    if points.iter().all(|&point| point == first) {
        let (x, y) = projection.point(first);
        path.push_circle(x, y, width / 2.0);
        return path.finish();
    }
    polyline(&mut path, points, projection);
    path.finish()?
        .stroke(&pen(width, LineCap::Round, LineJoin::Round), 1.0)
}

pub(super) fn polyline(path: &mut PathBuilder, points: &[WorldPoint], projection: Projection) {
    for (index, &point) in points.iter().enumerate() {
        let (x, y) = projection.point(point);
        if index == 0 {
            path.move_to(x, y);
        } else {
            path.line_to(x, y);
        }
    }
}

fn pixel_box(rect: WorldRect, projection: Projection) -> Option<Rect> {
    let (left, top) = projection.point(rect.min());
    let (right, bottom) = projection.point(rect.max());
    Rect::from_ltrb(left, top, right, bottom)
}

fn pen(width: f32, line_cap: LineCap, line_join: LineJoin) -> Stroke {
    Stroke {
        width,
        miter_limit: MITER_LIMIT,
        line_cap,
        line_join,
        dash: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::PixelsPerCell;

    fn projection() -> Projection {
        Projection {
            corner: WorldPoint::new(0.0, 0.0).unwrap(),
            pixels_per_cell: PixelsPerCell::new(10.0).unwrap(),
        }
    }

    fn assert_near(found: [f32; 2], expected: [f32; 2]) {
        let close = found
            .iter()
            .zip(expected)
            .all(|(a, b)| (a - b).abs() < 1e-3);
        assert!(close, "{found:?} != {expected:?}");
    }

    fn point(x: f32, y: f32) -> WorldPoint {
        WorldPoint::new(x, y).unwrap()
    }

    #[test]
    fn repeated_point_is_one_disc_of_the_brush_width() {
        let dab = [point(1.0, 1.0), point(1.0, 1.0)];
        let found = brush_outline(&dab, 4.0, projection()).unwrap().bounds();
        assert_near([found.left(), found.top()], [8.0, 8.0]);
        assert_near([found.right(), found.bottom()], [12.0, 12.0]);
    }

    #[test]
    fn stroke_grows_by_half_the_width_with_round_ends() {
        let line = [point(1.0, 1.0), point(3.0, 1.0)];
        let found = brush_outline(&line, 4.0, projection()).unwrap().bounds();
        assert_near([found.left(), found.right()], [8.0, 32.0]);
    }

    #[test]
    fn cells_make_one_path_around_all_of_them() {
        let cells = [CellCoord::new(0, 0), CellCoord::new(2, 1)];
        let found = cells_path(&cells, projection()).unwrap().bounds();
        let expected = Rect::from_ltrb(0.0, 0.0, 30.0, 20.0).unwrap();
        assert_eq!(found, expected);
    }
}
