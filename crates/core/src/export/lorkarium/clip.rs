//! Coordenadas do arquivo (casas a partir do canto da área) e o recorte de uma
//! polilinha no retângulo da área.

use crate::document::ExportArea;
use crate::geometry::WorldPoint;

/// Um ponto em casas, a partir do canto superior esquerdo da área.
pub(super) type CellPoint = [f64; 2];

/// Onde a área começa no mundo e quanto ela mede.
#[derive(Debug, Clone, Copy)]
pub(super) struct Frame {
    origin: CellPoint,
    size: CellPoint,
}

impl Frame {
    pub(super) fn of(area: ExportArea) -> Self {
        let origin = area.origin();
        Self {
            origin: [f64::from(origin.x()), f64::from(origin.y())],
            size: [f64::from(area.columns()), f64::from(area.rows())],
        }
    }

    pub(super) fn local(self, point: WorldPoint) -> CellPoint {
        [
            f64::from(point.x()) - self.origin[0],
            f64::from(point.y()) - self.origin[1],
        ]
    }

    /// Se o ponto local está na área, borda inclusive.
    pub(super) fn contains(self, [x, y]: CellPoint) -> bool {
        (0.0..=self.size[0]).contains(&x) && (0.0..=self.size[1]).contains(&y)
    }

    /// Os pedaços de `points` dentro da área: sair e voltar parte a linha.
    pub(super) fn clip(self, points: &[CellPoint]) -> Vec<Vec<CellPoint>> {
        let mut pieces: Vec<Vec<CellPoint>> = Vec::new();
        let mut open = false;
        for pair in points.windows(2) {
            let Some(cut) = self.clip_segment(pair[0], pair[1]) else {
                open = false;
                continue;
            };
            match pieces.last_mut() {
                Some(piece) if open && cut.keeps_start => piece.push(cut.to),
                _ => pieces.push(vec![cut.from, cut.to]),
            }
            open = cut.keeps_end;
        }
        pieces
    }

    /// Liang-Barsky: o trecho do segmento dentro do retângulo.
    fn clip_segment(self, from: CellPoint, to: CellPoint) -> Option<Cut> {
        let mut inside = (0.0_f64, 1.0_f64);
        for axis in [0, 1] {
            let delta = to[axis] - from[axis];
            narrow(&mut inside, -delta, from[axis])?;
            narrow(&mut inside, delta, self.size[axis] - from[axis])?;
        }
        let keeps_start = inside.0 <= 0.0;
        let keeps_end = inside.1 >= 1.0;
        let at = |fraction: f64| {
            [
                from[0] + (to[0] - from[0]) * fraction,
                from[1] + (to[1] - from[1]) * fraction,
            ]
        };
        Some(Cut {
            from: if keeps_start { from } else { at(inside.0) },
            to: if keeps_end { to } else { at(inside.1) },
            keeps_start,
            keeps_end,
        })
    }
}

/// O que sobrou de um segmento e se as pontas dele ficaram.
struct Cut {
    from: CellPoint,
    to: CellPoint,
    keeps_start: bool,
    keeps_end: bool,
}

/// Aperta o intervalo com a meia-reta `direction × fração <= room`.
fn narrow(inside: &mut (f64, f64), direction: f64, room: f64) -> Option<()> {
    if direction == 0.0 {
        return (room >= 0.0).then_some(());
    }
    let limit = room / direction;
    if direction < 0.0 {
        inside.0 = inside.0.max(limit);
    } else {
        inside.1 = inside.1.min(limit);
    }
    (inside.0 <= inside.1).then_some(())
}

/// Duas casas decimais, sem o `-0.0`.
pub(super) fn hundredths(value: f64) -> f64 {
    (value * 100.0).round() / 100.0 + 0.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::CellCoord;

    fn frame() -> Frame {
        Frame::of(ExportArea::new(CellCoord::new(-2, 1), 4, 4).unwrap())
    }

    #[test]
    fn local_coordinates_start_at_the_area_corner() {
        let point = WorldPoint::new(-1.0, 3.0).unwrap();
        assert_eq!(frame().local(point), [1.0, 2.0]);
    }

    #[test]
    fn line_that_leaves_and_comes_back_is_split_in_two() {
        let path = [[1.0, 1.0], [6.0, 1.0], [6.0, 3.0], [1.0, 3.0]];
        assert_eq!(
            frame().clip(&path),
            vec![vec![[1.0, 1.0], [4.0, 1.0]], vec![[4.0, 3.0], [1.0, 3.0]]]
        );
    }

    #[test]
    fn line_along_the_edge_stays_whole() {
        let path = [[0.0, 0.0], [4.0, 0.0], [4.0, 4.0]];
        assert_eq!(frame().clip(&path), vec![path.to_vec()]);
    }

    #[test]
    fn line_outside_the_area_is_gone() {
        assert_eq!(
            frame().clip(&[[5.0, 0.0], [5.0, 4.0]]),
            Vec::<Vec<CellPoint>>::new()
        );
    }

    #[test]
    fn hundredths_round_and_drop_the_negative_zero() {
        assert_eq!(hundredths(1.006), 1.01);
        assert_eq!(hundredths(-0.001).to_bits(), 0.0_f64.to_bits());
    }
}
