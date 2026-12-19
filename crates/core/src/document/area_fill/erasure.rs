//! Os recortes da borracha "por onde passa": acrescentar, saber o que ela
//! toca, o que continua pintado, e levar o recorte junto da forma movida.

use super::AreaFill;
use crate::document::brush::BrushPath;
use crate::geometry::{
    AffineMap, ShapeGeometry, WorldError, WorldPoint, WorldRect, distance_to_polyline,
};

/// O maior passo entre duas amostras do caminho da borracha, em células.
const MAX_SAMPLE_STEP: f32 = 0.25;

impl AreaFill {
    /// Os recortes, na ordem em que foram feitos.
    ///
    /// # Examples
    ///
    /// ```
    /// # use daidalos_core::document::{AreaFill, ShapeId};
    /// # use daidalos_core::geometry::{ShapeGeometry, WorldPoint};
    /// # use uuid::Uuid;
    /// # let circle = ShapeGeometry::ellipse(WorldPoint::new(0.0, 0.0)?, 1.0, 1.0)?;
    /// let fill = AreaFill::new(ShapeId::from_uuid(Uuid::nil()), circle, None, None);
    /// assert!(fill.erasures().is_empty());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn erasures(&self) -> &[BrushPath] {
        &self.erasures
    }

    /// O mesmo item com mais um recorte.
    ///
    /// # Examples
    ///
    /// ```
    /// # use daidalos_core::document::{AreaFill, BrushPath, BrushWidth, ShapeId, Softness};
    /// # use daidalos_core::geometry::{ShapeGeometry, WorldPoint};
    /// # use uuid::Uuid;
    /// let center = WorldPoint::new(0.0, 0.0)?;
    /// let circle = ShapeGeometry::ellipse(center, 1.0, 1.0)?;
    /// let fill = AreaFill::new(ShapeId::from_uuid(Uuid::nil()), circle, None, None);
    /// let dab = BrushPath::new(vec![center], BrushWidth::DEFAULT, Softness::DEFAULT)?;
    /// assert_eq!(fill.erased(dab.clone()).erasures(), [dab]);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn erased(&self, eraser: BrushPath) -> Self {
        let mut item = self.clone();
        item.erasures.push(eraser);
        item
    }

    /// Se a borracha passa pelo item (o contorno conta meia espessura). O
    /// caminho é amostrado a passo `<= min(largura / 4, 0.25)`; os recortes já
    /// feitos não contam.
    ///
    /// # Examples
    ///
    /// ```
    /// # use daidalos_core::document::{AreaFill, BrushPath, BrushWidth, ShapeId, Softness};
    /// # use daidalos_core::geometry::{ShapeGeometry, WorldPoint};
    /// # use uuid::Uuid;
    /// # let circle = ShapeGeometry::ellipse(WorldPoint::new(0.0, 0.0)?, 1.0, 1.0)?;
    /// let fill = AreaFill::new(ShapeId::from_uuid(Uuid::nil()), circle, None, None);
    /// let far = vec![WorldPoint::new(9.0, 9.0)?];
    /// let eraser = BrushPath::new(far, BrushWidth::DEFAULT, Softness::DEFAULT)?;
    /// assert!(!fill.touched_by(&eraser));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn touched_by(&self, eraser: &BrushPath) -> bool {
        let half_eraser = eraser.width().get() / 2.0;
        let half_stroke = self
            .stroke
            .as_ref()
            .map_or(0.0, |stroke| stroke.width.get() / 2.0);
        let reach = half_eraser + half_stroke;
        let step = (eraser.width().get() / 4.0).min(MAX_SAMPLE_STEP);
        let bounds = self.bounds();
        samples(eraser.points(), step)
            .filter(|&at| near(bounds, at, reach))
            .any(|at| self.geometry.distance_to(at) <= reach)
    }

    /// Se o ponto continua pintado: dentro da geometria e fora do miolo
    /// ([`Softness::edge`](crate::document::Softness::edge)) de todo recorte.
    ///
    /// # Examples
    ///
    /// ```
    /// # use daidalos_core::document::{AreaFill, ShapeId};
    /// # use daidalos_core::geometry::{ShapeGeometry, WorldPoint};
    /// # use uuid::Uuid;
    /// let center = WorldPoint::new(0.0, 0.0)?;
    /// let circle = ShapeGeometry::ellipse(center, 1.0, 1.0)?;
    /// let fill = AreaFill::new(ShapeId::from_uuid(Uuid::nil()), circle, None, None);
    /// assert!(fill.paints(center));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn paints(&self, point: WorldPoint) -> bool {
        self.geometry.contains(point) && !self.erasures.iter().any(|cut| clears(cut, point))
    }

    /// A forma do item trocada por `shape`, com os pontos dos recortes levados
    /// pelo mesmo mapa afim da caixa antiga para a nova (mover e
    /// redimensionar); a largura de cada recorte não muda.
    ///
    /// # Errors
    ///
    /// [`WorldError`] quando um ponto de recorte sairia do alcance de `f32`.
    ///
    /// # Examples
    ///
    /// ```
    /// # use daidalos_core::document::{AreaFill, ShapeId};
    /// # use daidalos_core::geometry::{ShapeGeometry, WorldPoint};
    /// # use uuid::Uuid;
    /// # let circle = ShapeGeometry::ellipse(WorldPoint::new(0.0, 0.0)?, 1.0, 1.0)?;
    /// let fill = AreaFill::new(ShapeId::from_uuid(Uuid::nil()), circle.clone(), None, None);
    /// let moved = circle.translated(5.0, 0.0)?;
    /// assert_eq!(fill.moved_to(moved.clone())?.geometry().shape(), Some(&moved));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn moved_to(&self, shape: ShapeGeometry) -> Result<Self, WorldError> {
        let map = AffineMap::between(self.bounds(), shape.bounds());
        let erasures = self
            .erasures
            .iter()
            .map(|cut| carried(cut, &map))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            geometry: shape.into(),
            erasures,
            ..self.clone()
        })
    }
}

/// Se o ponto cai no miolo do recorte; a borda desfocada não conta.
fn clears(cut: &BrushPath, point: WorldPoint) -> bool {
    let core = cut.softness().edge(cut.width()).core_width;
    distance_to_polyline(cut.points(), point) <= core / 2.0
}

/// Se o ponto está a até `reach` da caixa: o corte barato antes da distância.
fn near(bounds: WorldRect, at: WorldPoint, reach: f32) -> bool {
    let x = bounds.min().x() - reach..=bounds.max().x() + reach;
    let y = bounds.min().y() - reach..=bounds.max().y() + reach;
    x.contains(&at.x()) && y.contains(&at.y())
}

/// Os pontos do caminho e os intermediários, a no máximo `step` um do outro.
fn samples(points: &[WorldPoint], step: f32) -> impl Iterator<Item = WorldPoint> {
    let between = points
        .windows(2)
        .flat_map(move |pair| segment_samples(pair[0], pair[1], step));
    points.iter().copied().chain(between)
}

/// Os pontos entre `start` e `end`, sem as duas pontas.
fn segment_samples(
    start: WorldPoint,
    end: WorldPoint,
    step: f32,
) -> impl Iterator<Item = WorldPoint> {
    let (dx, dy) = (end.x() - start.x(), end.y() - start.y());
    let pieces = (dx.hypot(dy) / step).ceil();
    std::iter::successors(Some(1.0_f32), |index| Some(index + 1.0))
        .take_while(move |&index| index < pieces)
        .filter_map(move |index| {
            let along = index / pieces;
            start.offset(dx * along, dy * along).ok()
        })
}

/// O recorte com os pontos levados pelo mapa; largura e desfoque iguais.
#[expect(
    clippy::expect_used,
    reason = "o mapa troca os pontos um a um: o traço continua com >= 1"
)]
pub(super) fn carried(cut: &BrushPath, map: &AffineMap) -> Result<BrushPath, WorldError> {
    let points = cut.points().iter().map(|&point| map.apply(point));
    let points = points.collect::<Result<_, _>>()?;
    Ok(BrushPath::new(points, cut.width(), cut.softness())
        .expect("a mapped path keeps its >= 1 points"))
}
