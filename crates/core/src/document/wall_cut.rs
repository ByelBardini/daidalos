//! O corte da parede pela Borracha: tira o trecho do eixo sob o caminho e
//! devolve os pedaços que sobram, com as portas e janelas no mesmo lugar.
//!
//! As contas são por comprimento ao longo do eixo, contado do primeiro ponto.

mod axis;
mod reach;

use super::brush::BrushWidth;
use super::ids::{OpeningId, WallId};
use super::opening::Opening;
use super::wall::Wall;
use crate::geometry::WorldPoint;
use axis::Axis;
use reach::{Span, overlaps, remaining, subtract};

/// Pedaço menor que isto, em células, é resto de borracha e sai junto.
const MIN_PIECE_LENGTH: f32 = 0.25;

impl Wall {
    /// As aberturas cujo vão o caminho alcança: as que um [`Wall::cut`] sem
    /// `keep` perderia.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{
    ///     BrushWidth, Color, Opening, OpeningId, OpeningKind, OpeningSpan, Paint, Wall, WallId,
    ///     WallThickness,
    /// };
    /// use daidalos_core::geometry::WorldPoint;
    /// use uuid::Uuid;
    ///
    /// let points = vec![WorldPoint::new(0.0, 0.0)?, WorldPoint::new(6.0, 0.0)?];
    /// let stone = Paint::Solid(Color::rgb(0x5b, 0x56, 0x4d));
    /// let id = WallId::from_uuid(Uuid::nil());
    /// let wall = Wall::new(id, points, false, WallThickness::DEFAULT, stone, vec![])?;
    /// let span = OpeningSpan::from_drag(&wall, 0, 2.0, 4.0, true).ok_or("fits")?;
    /// let door = OpeningId::from_uuid(Uuid::from_u128(1));
    /// let wall = wall.with_opening_added(span.into_opening(door, OpeningKind::Door))?;
    /// let under = wall.openings_under(&[WorldPoint::new(3.0, 0.0)?], BrushWidth::new(1.0)?);
    /// assert_eq!(under, [door]);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn openings_under(&self, path: &[WorldPoint], width: BrushWidth) -> Vec<OpeningId> {
        let axis = Axis::of(self);
        let reached = reach::reached(&axis, path, width);
        let under = self
            .openings()
            .iter()
            .filter(|opening| (axis.span_of(opening)).is_some_and(|span| overlaps(&reached, span)));
        under.map(|opening| opening.id).collect()
    }

    /// Os pedaços que sobram depois de tirar o trecho do eixo a até
    /// `width / 2` do caminho, na ordem do eixo. O primeiro mantém o id, os
    /// outros recebem `new_id()`; espessura, pintura e grupo ficam. O vão de
    /// cada abertura de `keep` não é cortado, esteja ela ainda na parede ou
    /// não; as outras só seguem num pedaço que as contenha inteiras.
    ///
    /// Uma parede fechada vira aberta. `None` quando nada é atingido; a lista
    /// vazia, quando a parede some.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_core::document::{BrushWidth, Color, Paint, Wall, WallId, WallThickness};
    /// use daidalos_core::geometry::WorldPoint;
    /// use uuid::Uuid;
    ///
    /// let points = vec![WorldPoint::new(0.0, 0.0)?, WorldPoint::new(6.0, 0.0)?];
    /// let stone = Paint::Solid(Color::rgb(0x5b, 0x56, 0x4d));
    /// let id = WallId::from_uuid(Uuid::nil());
    /// let wall = Wall::new(id, points, false, WallThickness::DEFAULT, stone, vec![])?;
    /// let click = [WorldPoint::new(3.0, 0.0)?];
    /// let new_id = || WallId::from_uuid(Uuid::from_u128(1));
    /// let pieces = wall.cut(&click, BrushWidth::new(1.0)?, &[], new_id);
    /// assert_eq!(pieces.map(|pieces| pieces.len()), Some(2));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    #[expect(
        clippy::too_many_arguments,
        reason = "o plano fixa a assinatura (path, width, keep, new_id) que a fase 10 chama"
    )]
    pub fn cut(
        &self,
        path: &[WorldPoint],
        width: BrushWidth,
        keep: &[Opening],
        mut new_id: impl FnMut() -> WallId,
    ) -> Option<Vec<Self>> {
        let axis = Axis::of(self);
        let kept: Vec<Span> = (keep.iter())
            .filter_map(|opening| axis.span_of(opening))
            .collect();
        let removed = subtract(reach::reached(&axis, path, width), &kept);
        if removed.is_empty() {
            return None;
        }
        let left = remaining(&removed, axis.length(), self.is_closed());
        let long = left
            .into_iter()
            .filter(|span| span.length() >= MIN_PIECE_LENGTH);
        long.enumerate()
            .map(|(index, span)| {
                let id = if index == 0 { self.id() } else { new_id() };
                self.piece(&axis, span, id)
            })
            .collect()
    }

    /// A parede aberta que ocupa `span` do eixo. `None` só se o
    /// arredondamento fizer o construtor recusar: aí o corte inteiro não
    /// acontece, em vez de perder um pedaço.
    fn piece(&self, axis: &Axis, span: Span, id: WallId) -> Option<Self> {
        let path = axis.stretch(span);
        let openings = (self.openings().iter())
            .filter_map(|opening| path.place(opening, axis.span_of(opening)?))
            .collect();
        let piece = Self::new(
            id,
            path.points(),
            false,
            self.thickness(),
            self.paint().clone(),
            openings,
        );
        Some(piece.ok()?.with_group(self.group()))
    }
}

#[cfg(test)]
mod tests;
