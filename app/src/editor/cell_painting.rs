//! O arraste da ferramenta Célula, sem UI: um quadrado de células sob o
//! cursor, o caminho entre dois eventos preenchido (arraste rápido não pula) e
//! um item só por arraste.

use std::collections::HashSet;

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{AreaFill, CellSet, FloorGeometry, LayerId, Paint, ShapeId};
use daidalos_core::geometry::{CellCoord, WorldError, WorldPoint, WorldRect};

use crate::editor::paint_settings::{CellSize, PaintSettings};

/// O maior salto entre dois eventos que ainda é preenchido, em células; além
/// disso não é um arraste, e só o destino entra.
const MAX_BRIDGE: i64 = 4096;

/// A caixa do quadrado que seria pintado com o cursor em `at`: o cursor da
/// ferramenta.
///
/// # Errors
///
/// [`WorldError`] quando o ponto sai do alcance das células.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::cell_painting::square_bounds;
/// use daidalos_app::editor::paint_settings::CellSize;
/// use daidalos_core::geometry::WorldPoint;
///
/// let square = square_bounds(WorldPoint::new(4.5, 4.5)?, CellSize::new(3)?)?;
/// assert_eq!(square.min(), WorldPoint::new(3.0, 3.0)?);
/// assert_eq!(square.max(), WorldPoint::new(6.0, 6.0)?);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn square_bounds(at: WorldPoint, size: CellSize) -> Result<WorldRect, WorldError> {
    let corner = corner_of(CellCoord::containing(at)?, size);
    let far = i32::from(size.get() - 1);
    let last = CellCoord::new(
        corner.x().saturating_add(far),
        corner.y().saturating_add(far),
    );
    Ok(corner.bounds().union(last.bounds()))
}

/// Um arraste de célula em andamento.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::cell_painting::CellStroke;
/// use daidalos_app::editor::paint_settings::PaintSettings;
/// use daidalos_core::document::ShapeId;
/// use daidalos_core::geometry::WorldPoint;
/// use uuid::Uuid;
///
/// let id = ShapeId::from_uuid(Uuid::from_u128(1));
/// let mut stroke = CellStroke::start(id, &PaintSettings::default(), WorldPoint::new(0.5, 0.5)?)?;
/// stroke.extend(WorldPoint::new(5.5, 0.5)?);
/// assert_eq!(stroke.item().bounds().width(), 6.0);
/// # Ok::<(), daidalos_core::geometry::WorldError>(())
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct CellStroke {
    id: ShapeId,
    paint: Paint,
    size: CellSize,
    under_cursor: CellCoord,
    cells: Vec<CellCoord>,
    seen: HashSet<CellCoord>,
}

impl CellStroke {
    /// O botão desceu em `at`.
    ///
    /// # Errors
    ///
    /// [`WorldError`] quando o ponto sai do alcance das células.
    pub fn start(
        id: ShapeId,
        settings: &PaintSettings,
        at: WorldPoint,
    ) -> Result<Self, WorldError> {
        let mut stroke = Self {
            id,
            paint: settings.paint.clone(),
            size: settings.cell_size,
            under_cursor: CellCoord::containing(at)?,
            cells: Vec::new(),
            seen: HashSet::new(),
        };
        stroke.stamp(stroke.under_cursor);
        Ok(stroke)
    }

    /// O cursor foi a `at`: pinta o quadrado em cada célula do caminho desde o
    /// evento anterior. Ponto fora do alcance das células é ignorado.
    pub fn extend(&mut self, at: WorldPoint) {
        let Ok(next) = CellCoord::containing(at) else {
            return;
        };
        for cell in cells_between(self.under_cursor, next) {
            self.stamp(cell);
        }
        self.under_cursor = next;
    }

    /// O item como ficaria se o botão subisse agora.
    ///
    /// # Panics
    ///
    /// Nunca: o arraste começa com um quadrado carimbado, sem repetir.
    #[must_use]
    #[expect(
        clippy::expect_used,
        reason = "o arraste começa com um quadrado carimbado e `seen` barra a repetida"
    )]
    pub fn item(&self) -> AreaFill {
        let cells = CellSet::new(self.cells.clone()).expect("stamped cells are unique and >= 1");
        let geometry = FloorGeometry::Cells(cells);
        AreaFill::new(self.id, geometry, Some(self.paint.clone()), None)
    }

    /// O botão subiu: o arraste inteiro entra como um item, num passo de undo.
    #[must_use]
    pub fn finish(self, layer: LayerId) -> EditCommand {
        EditCommand::AddShape {
            layer,
            shape: self.item(),
        }
    }

    fn stamp(&mut self, center: CellCoord) {
        for cell in square_cells(center, self.size) {
            if self.seen.insert(cell) {
                self.cells.push(cell);
            }
        }
    }
}

/// As células do quadrado N×N em volta de `center`, linha a linha.
fn square_cells(center: CellCoord, size: CellSize) -> impl Iterator<Item = CellCoord> {
    let corner = corner_of(center, size);
    let width = i32::from(size.get());
    (0..width * width).map(move |index| {
        let x = corner.x().saturating_add(index % width);
        CellCoord::new(x, corner.y().saturating_add(index / width))
    })
}

/// O canto de cima à esquerda do quadrado N×N: `célula − (N − 1) / 2`.
fn corner_of(center: CellCoord, size: CellSize) -> CellCoord {
    let back = i32::from((size.get() - 1) / 2);
    CellCoord::new(
        center.x().saturating_sub(back),
        center.y().saturating_sub(back),
    )
}

/// As células da reta de `from` (de fora) até `to` (incluída), uma por passo do
/// eixo mais longo.
fn cells_between(from: CellCoord, to: CellCoord) -> Vec<CellCoord> {
    let dx = i64::from(to.x()) - i64::from(from.x());
    let dy = i64::from(to.y()) - i64::from(from.y());
    let steps = dx.abs().max(dy.abs());
    if steps > MAX_BRIDGE {
        return vec![to];
    }
    let along = |start: i32, delta: i64, step: i64| {
        // Divisão arredondada para o inteiro mais perto, sem passar por float.
        let moved = (2 * delta * step + steps).div_euclid(2 * steps);
        i32::try_from(i64::from(start) + moved).ok()
    };
    (1..=steps)
        .filter_map(|step| {
            Some(CellCoord::new(
                along(from.x(), dx, step)?,
                along(from.y(), dy, step)?,
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use daidalos_core::document::{Color, DocumentName, MapDocument};
    use uuid::Uuid;

    use super::*;

    fn point(x: f32, y: f32) -> WorldPoint {
        WorldPoint::new(x, y).expect("finite")
    }

    fn settings(size: u8) -> PaintSettings {
        PaintSettings {
            paint: Paint::Solid(Color::rgb(1, 2, 3)),
            cell_size: CellSize::new(size).expect("in range"),
            ..PaintSettings::default()
        }
    }

    fn started(size: u8, x: f32, y: f32) -> CellStroke {
        let id = ShapeId::from_uuid(Uuid::from_u128(1));
        CellStroke::start(id, &settings(size), point(x, y)).expect("in range")
    }

    fn cells_of(stroke: &CellStroke) -> Vec<(i32, i32)> {
        let item = stroke.item();
        let set = match item.geometry() {
            FloorGeometry::Cells(set) => Some(set),
            _ => None,
        }
        .expect("a cell item");
        let mut cells: Vec<_> = set
            .cells()
            .iter()
            .map(|cell| (cell.x(), cell.y()))
            .collect();
        cells.sort_unstable();
        cells
    }

    fn square(from: (i32, i32), side: i32) -> Vec<(i32, i32)> {
        (from.0..from.0 + side)
            .flat_map(|x| (from.1..from.1 + side).map(move |y| (x, y)))
            .collect()
    }

    #[test]
    fn size_one_two_and_three_cover_their_squares() {
        assert_eq!(cells_of(&started(1, 4.5, 4.5)), square((4, 4), 1));
        assert_eq!(cells_of(&started(2, 4.5, 4.5)), square((4, 4), 2));
        assert_eq!(cells_of(&started(3, 4.5, 4.5)), square((3, 3), 3));
    }

    #[test]
    fn negative_points_fall_in_negative_cells() {
        assert_eq!(cells_of(&started(1, -0.5, -2.5)), [(-1, -3)]);
        assert_eq!(cells_of(&started(3, -0.5, -0.5)), square((-2, -2), 3));
    }

    #[test]
    fn fast_horizontal_drag_skips_no_cell() {
        let mut stroke = started(1, 0.5, 0.5);
        stroke.extend(point(5.5, 0.5));
        let row: Vec<_> = (0..=5).map(|x| (x, 0)).collect();
        assert_eq!(cells_of(&stroke), row);
    }

    #[test]
    fn diagonal_drag_backwards_follows_the_line() {
        let mut stroke = started(1, 0.5, 0.5);
        stroke.extend(point(-3.5, -1.5));
        assert_eq!(
            cells_of(&stroke),
            [(-4, -2), (-3, -1), (-2, -1), (-1, 0), (0, 0)]
        );
    }

    #[test]
    fn passing_again_over_a_cell_does_not_repeat_it() {
        let mut stroke = started(2, 0.5, 0.5);
        stroke.extend(point(1.5, 0.5));
        stroke.extend(point(0.5, 0.5));
        assert_eq!(cells_of(&stroke).len(), 6);
    }

    #[test]
    fn a_jump_too_long_to_be_a_drag_paints_only_the_destination() {
        let mut stroke = started(1, 0.5, 0.5);
        stroke.extend(point(100_000.5, 0.5));
        assert_eq!(cells_of(&stroke), [(0, 0), (100_000, 0)]);
    }

    #[test]
    fn point_outside_the_cell_range_starts_nothing_and_is_skipped() {
        let id = ShapeId::from_uuid(Uuid::from_u128(1));
        assert!(CellStroke::start(id, &settings(1), point(1.0e20, 0.0)).is_err());
        let mut stroke = started(1, 0.5, 0.5);
        stroke.extend(point(1.0e20, 0.0));
        assert_eq!(cells_of(&stroke), [(0, 0)]);
    }

    #[test]
    fn the_cursor_square_is_the_one_that_gets_painted() {
        let bounds = square_bounds(point(4.5, 4.5), CellSize::new(2).expect("in range"));
        assert_eq!(
            bounds.expect("in range"),
            started(2, 4.5, 4.5).item().bounds()
        );
    }

    #[test]
    fn one_drag_is_one_item_that_one_undo_removes() {
        let mut document = MapDocument::new(DocumentName::new("Cripta").expect("valid"));
        let before = document.clone();
        let mut stroke = started(1, 0.5, 0.5);
        stroke.extend(point(2.5, 0.5));
        let item = stroke.item();
        assert_eq!(item.fill(), Some(&Paint::Solid(Color::rgb(1, 2, 3))));
        let command = stroke.finish(LayerId::FIRST);
        assert_eq!(
            command,
            EditCommand::AddShape {
                layer: LayerId::FIRST,
                shape: item
            }
        );
        let inverse = command.apply(&mut document).expect("floor layer");
        inverse.apply(&mut document).expect("undo");
        assert_eq!(document, before);
    }
}
