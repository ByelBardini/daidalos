//! O eixo da parede medido por comprimento, e um trecho dele.

use super::reach::Span;
use crate::document::opening::{Opening, SegmentFraction};
use crate::document::wall::{Wall, WallSegment, opening_span};
use crate::geometry::WorldPoint;

/// Folga para uma ponta de trecho que cai num vértice ou na beira de um vão:
/// a mesma do encaixe da parede.
const SNAP: f32 = 1e-4;

/// Os segmentos da parede, cada um com a distância do seu início ao primeiro
/// ponto.
pub(super) struct Axis {
    segments: Vec<(f32, WallSegment)>,
    length: f32,
    closed: bool,
}

impl Axis {
    pub(super) fn of(wall: &Wall) -> Self {
        let mut length = 0.0;
        let segments = (wall.segments())
            .map(|segment| {
                let start = length;
                length += segment.length();
                (start, segment)
            })
            .collect();
        Self {
            segments,
            length,
            closed: wall.is_closed(),
        }
    }

    pub(super) const fn length(&self) -> f32 {
        self.length
    }

    pub(super) fn segments(&self) -> &[(f32, WallSegment)] {
        &self.segments
    }

    /// O trecho do eixo que a abertura ocupa; `None` se o segmento não existe.
    pub(super) fn span_of(&self, opening: &Opening) -> Option<Span> {
        let &(start, segment) = self.segments.get(opening.segment)?;
        let (from, to) = opening_span(opening, segment.length());
        Some(Span {
            from: start + from,
            to: start + to,
        })
    }

    /// Os vértices de `span`: as duas pontas e os que há no meio. Numa fechada,
    /// `span.to` pode passar do fim, dando a volta pelo ponto de fechamento.
    pub(super) fn stretch(&self, span: Span) -> Stretch {
        let mut vertices: Vec<(f32, WorldPoint)> = Vec::new();
        vertices.extend(self.point_at(span.from).map(|point| (span.from, point)));
        for (at, point) in self.between(span) {
            if vertices.last().is_none_or(|&(last, _)| at > last + SNAP) {
                vertices.push((at, point));
            }
        }
        vertices.extend(self.point_at(span.to).map(|point| (span.to, point)));
        Stretch {
            vertices,
            turn: self.length,
        }
    }

    /// Os vértices da parede estritamente dentro de `span`.
    fn between(&self, span: Span) -> impl Iterator<Item = (f32, WorldPoint)> + '_ {
        let turns = if self.closed { 2 } else { 1 };
        [0.0, self.length]
            .into_iter()
            .take(turns)
            .flat_map(|turn| self.vertices().map(move |(at, point)| (at + turn, point)))
            .filter(move |&(at, _)| at > span.from + SNAP && at < span.to - SNAP)
    }

    /// O começo de cada segmento e, na aberta, o último ponto. Na fechada o fim
    /// é o começo da volta seguinte.
    fn vertices(&self) -> impl Iterator<Item = (f32, WorldPoint)> + '_ {
        let starts = self
            .segments
            .iter()
            .map(|&(at, segment)| (at, segment.start));
        let last = (self.segments.last()).filter(|_| !self.closed);
        starts.chain(last.map(|&(_, segment)| (self.length, segment.end)))
    }

    /// O ponto a `at` células do começo; perto de um vértice, o próprio vértice.
    fn point_at(&self, at: f32) -> Option<WorldPoint> {
        let at = if at > self.length + SNAP {
            at - self.length
        } else {
            at
        };
        let &(start, segment) = (self.segments.iter().rev())
            .find(|(start, _)| *start <= at + SNAP)
            .or(self.segments.first())?;
        let along = (at - start) / segment.length();
        if (at - start).abs() <= SNAP {
            return Some(segment.start);
        }
        if (at - start - segment.length()).abs() <= SNAP {
            return Some(segment.end);
        }
        let (dx, dy) = (
            segment.end.x() - segment.start.x(),
            segment.end.y() - segment.start.y(),
        );
        segment.start.offset(dx * along, dy * along).ok()
    }
}

/// Um trecho do eixo, já em pontos, cada um com a sua distância no eixo.
pub(super) struct Stretch {
    vertices: Vec<(f32, WorldPoint)>,
    turn: f32,
}

impl Stretch {
    pub(super) fn points(&self) -> Vec<WorldPoint> {
        self.vertices.iter().map(|&(_, point)| point).collect()
    }

    /// A abertura neste trecho, no mesmo lugar do mundo; `None` se ele não a
    /// contém inteira.
    pub(super) fn place(&self, opening: &Opening, span: Span) -> Option<Opening> {
        let (from, to) = (self.vertices.first()?.0, self.vertices.last()?.0);
        let span = [0.0, self.turn]
            .map(|turn| Span {
                from: span.from + turn,
                to: span.to + turn,
            })
            .into_iter()
            .find(|span| span.from >= from - SNAP && span.to <= to + SNAP)?;
        let middle = f32::midpoint(span.from, span.to);
        let (segment, pair) =
            (self.vertices.windows(2).enumerate()).find(|(_, pair)| middle <= pair[1].0)?;
        let fraction = (middle - pair[0].0) / (pair[1].0 - pair[0].0);
        let center = SegmentFraction::new(fraction.clamp(0.0, 1.0)).ok()?;
        Some(Opening {
            segment,
            center,
            ..opening.clone()
        })
    }
}
