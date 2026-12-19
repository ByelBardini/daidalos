use super::WorldPoint;
use crate::document::{Opening, Wall, WallSegment};

/// Tolerância das comparações de distância ao longo do segmento, a mesma do
/// "cabe" da parede: um vão encostado na ponta não gera trecho de comprimento 0.
const EDGE_TOLERANCE: f32 = 1e-4;

/// Os trechos visíveis da parede: a polilinha menos os vãos das aberturas.
/// Cada trecho é uma sequência de pontos; um trecho que atravessa um vértice
/// o mantém no meio (a junta não se perde). Sem abertura vem um trecho só com
/// os pontos da parede, e a fechada repete o primeiro ponto no fim. Numa
/// parede fechada, os trechos que se encontram no ponto de fechamento viram um.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{OpeningSprite,
///     Color, Opening, OpeningId, OpeningKind, OpeningWidth, Paint, SegmentFraction, Wall, WallId,
///     WallThickness,
/// };
/// use daidalos_core::geometry::{wall_pieces, WorldPoint};
/// use uuid::Uuid;
///
/// let door = Opening {
///     id: OpeningId::from_uuid(Uuid::from_u128(2)),
///     kind: OpeningKind::Door,
///     segment: 0,
///     center: SegmentFraction::MIDDLE,
///     width: OpeningWidth::DEFAULT,
///     sprite: OpeningSprite::DoorWood,
///     open: false,
///     flip_x: false,
///     flip_y: false,
/// };
/// let wall = Wall::new(
///     WallId::from_uuid(Uuid::from_u128(1)),
///     vec![WorldPoint::new(0.0, 0.0)?, WorldPoint::new(6.0, 0.0)?],
///     false,
///     WallThickness::DEFAULT,
///     Paint::Solid(Color::rgb(0x5b, 0x56, 0x4d)),
///     vec![door],
/// )?;
/// assert_eq!(wall_pieces(&wall).len(), 2);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[must_use]
pub fn wall_pieces(wall: &Wall) -> Vec<Vec<WorldPoint>> {
    let mut pieces = Vec::new();
    let mut current: Vec<WorldPoint> = Vec::new();
    for (index, segment) in wall.segments().enumerate() {
        let length = segment.length();
        for (from, to) in visible_spans(wall.openings(), index, length) {
            extend_with_span(&mut pieces, &mut current, segment, (from, to));
        }
    }
    flush(&mut pieces, &mut current);
    if wall.is_closed() {
        join_at_closing_corner(&mut pieces, wall.points()[0]);
    }
    pieces
}

fn visible_spans(openings: &[Opening], segment: usize, length: f32) -> Vec<(f32, f32)> {
    let mut gaps: Vec<(f32, f32)> = openings
        .iter()
        .filter(|opening| opening.segment == segment)
        .map(|opening| gap_of(opening, length))
        .collect();
    gaps.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut spans = Vec::new();
    let mut cursor = 0.0;
    for (start, end) in gaps {
        if start - cursor > EDGE_TOLERANCE {
            spans.push((cursor, start));
        }
        cursor = cursor.max(end);
    }
    if length - cursor > EDGE_TOLERANCE {
        spans.push((cursor, length));
    }
    spans
}

/// As pontas do vão de `opening` no eixo da parede; `None` quando o segmento
/// não existe.
pub(crate) fn opening_gap(wall: &Wall, opening: &Opening) -> Option<(WorldPoint, WorldPoint)> {
    let segment = wall.segments().nth(opening.segment)?;
    let (from, to) = gap_of(opening, segment.length());
    Some((point_at(segment, from), point_at(segment, to)))
}

fn gap_of(opening: &Opening, length: f32) -> (f32, f32) {
    let center = opening.center.get() * length;
    let half = opening.width.get() / 2.0;
    ((center - half).max(0.0), (center + half).min(length))
}

fn extend_with_span(
    pieces: &mut Vec<Vec<WorldPoint>>,
    current: &mut Vec<WorldPoint>,
    segment: WallSegment,
    (from, to): (f32, f32),
) {
    let length = segment.length();
    if from > EDGE_TOLERANCE || current.is_empty() {
        flush(pieces, current);
        current.push(point_at(segment, from));
    }
    current.push(point_at(segment, to));
    if to < length - EDGE_TOLERANCE {
        flush(pieces, current);
    }
}

fn point_at(segment: WallSegment, distance: f32) -> WorldPoint {
    let length = segment.length();
    if distance <= EDGE_TOLERANCE {
        return segment.start;
    }
    if distance >= length - EDGE_TOLERANCE {
        return segment.end;
    }
    let fraction = distance / length;
    let x = segment.start.x() + (segment.end.x() - segment.start.x()) * fraction;
    let y = segment.start.y() + (segment.end.y() - segment.start.y()) * fraction;
    WorldPoint::new(x, y).unwrap_or(segment.start)
}

fn flush(pieces: &mut Vec<Vec<WorldPoint>>, current: &mut Vec<WorldPoint>) {
    let piece = std::mem::take(current);
    if piece.len() >= 2 {
        pieces.push(piece);
    }
}

fn join_at_closing_corner(pieces: &mut Vec<Vec<WorldPoint>>, corner: WorldPoint) {
    if pieces.len() < 2 {
        return;
    }
    let starts_at_corner = pieces.first().and_then(|piece| piece.first()) == Some(&corner);
    let ends_at_corner = pieces.last().and_then(|piece| piece.last()) == Some(&corner);
    if !(starts_at_corner && ends_at_corner) {
        return;
    }
    let first = pieces.remove(0);
    if let Some(last) = pieces.last_mut() {
        last.extend(first.into_iter().skip(1));
    }
}

#[cfg(test)]
mod tests;
