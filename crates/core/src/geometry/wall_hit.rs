use super::WorldPoint;
use crate::document::{OpeningWidth, SegmentFraction, Wall, WallSegment};

const STEP: f32 = 0.5;
const CLICK_WIDTH: f32 = 1.0;
const MIN_WIDTH: f32 = 0.5;
const MAX_WIDTH: f32 = 4.0;

/// O segmento de parede mais próximo de um ponto.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SegmentHit {
    /// Índice da parede na fatia consultada.
    pub wall_index: usize,
    /// Índice do segmento dentro da parede (o `segment` das aberturas).
    pub segment: usize,
    /// Distância do ponto ao segmento, em células.
    pub distance: f32,
    /// Onde o ponto projetado cai no segmento: 0 no início, 1 no fim.
    pub fraction: SegmentFraction,
}

/// Onde uma abertura se encaixa num segmento: centro e largura.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OpeningSlot {
    /// O centro, como fração do segmento.
    pub center: SegmentFraction,
    /// A largura, em células.
    pub width: OpeningWidth,
}

/// O segmento mais próximo do `point` dentro do `reach` (distância máxima, em
/// células, inclusive). No empate vence a primeira parede e o primeiro
/// segmento.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{Color, Paint, Wall, WallId, WallThickness};
/// use daidalos_core::geometry::{nearest_segment, WorldPoint};
/// use uuid::Uuid;
///
/// let wall = Wall::new(
///     WallId::from_uuid(Uuid::from_u128(1)),
///     vec![WorldPoint::new(0.0, 0.0)?, WorldPoint::new(6.0, 0.0)?],
///     false,
///     WallThickness::DEFAULT,
///     Paint::Solid(Color::rgb(0x5b, 0x56, 0x4d)),
///     vec![],
/// )?;
/// let hit = nearest_segment(&[wall], WorldPoint::new(3.0, 0.1)?, 0.3);
/// assert_eq!(hit.map(|hit| hit.segment), Some(0));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[must_use]
pub fn nearest_segment(walls: &[Wall], point: WorldPoint, reach: f32) -> Option<SegmentHit> {
    let mut best: Option<SegmentHit> = None;
    for (wall_index, wall) in walls.iter().enumerate() {
        for (segment, geometry) in wall.segments().enumerate() {
            let (distance, along) = project(geometry, point);
            let closer = best.is_none_or(|hit| distance < hit.distance);
            if distance <= reach && closer {
                let fraction = SegmentFraction::new(along).ok()?;
                best = Some(SegmentHit {
                    wall_index,
                    segment,
                    distance,
                    fraction,
                });
            }
        }
    }
    best
}

fn project(segment: WallSegment, point: WorldPoint) -> (f32, f32) {
    let dx = segment.end.x() - segment.start.x();
    let dy = segment.end.y() - segment.start.y();
    let px = point.x() - segment.start.x();
    let py = point.y() - segment.start.y();
    let along = ((px * dx + py * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    let distance = (px - dx * along).hypot(py - dy * along);
    (distance, along)
}

/// O encaixe de uma abertura arrastada de `from` a `to` (distâncias ao longo
/// do `segment`, a partir do início). Com `snap` as pontas vão para passos de
/// 0,5; a largura fica em 0,5..=4 e a abertura nunca passa das pontas do
/// segmento. Sem arraste (`from == to`) a largura é 1, centrada no ponto.
/// `None` quando o segmento é mais curto que 0,5.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::WallSegment;
/// use daidalos_core::geometry::{slot_along, WorldPoint};
///
/// let segment = WallSegment { start: WorldPoint::new(0.0, 0.0)?, end: WorldPoint::new(6.0, 0.0)? };
/// let slot = slot_along(segment, 2.0, 4.0, true);
/// assert_eq!(slot.map(|slot| slot.width.get()), Some(2.0));
/// # Ok::<(), daidalos_core::geometry::WorldError>(())
/// ```
#[must_use]
pub fn slot_along(segment: WallSegment, from: f32, to: f32, snap: bool) -> Option<OpeningSlot> {
    let length = segment.length();
    if length.is_nan() || length < MIN_WIDTH {
        return None;
    }
    let (low, width) = span_along(length, from, to, snap);
    let low = low.clamp(0.0, length - width);
    let center = SegmentFraction::new((low + width / 2.0) / length).ok()?;
    Some(OpeningSlot {
        center,
        width: OpeningWidth::new(width).ok()?,
    })
}

fn span_along(length: f32, from: f32, to: f32, snap: bool) -> (f32, f32) {
    let place = |value: f32| {
        let inside = value.clamp(0.0, length);
        if snap {
            snapped(inside).min(length)
        } else {
            inside
        }
    };
    if (to - from).abs() <= f32::EPSILON {
        click_span(place(from), length)
    } else {
        drag_span(place(from), place(to), length)
    }
}

fn snapped(value: f32) -> f32 {
    (value / STEP).round() * STEP
}

fn click_span(at: f32, length: f32) -> (f32, f32) {
    let width = CLICK_WIDTH.min(length);
    (at - width / 2.0, width)
}

fn drag_span(anchor: f32, moving: f32, length: f32) -> (f32, f32) {
    let raw = (moving - anchor).abs();
    let width = raw.clamp(MIN_WIDTH, MAX_WIDTH).min(length);
    let low = if moving >= anchor {
        anchor
    } else {
        anchor - width
    };
    (low, width)
}

#[cfg(test)]
mod tests;
