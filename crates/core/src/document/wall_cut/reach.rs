//! Que trechos do eixo o caminho da Borracha alcança, e o que sobra deles.

use super::axis::Axis;
use crate::document::brush::BrushWidth;
use crate::document::wall::WallSegment;
use crate::geometry::{WorldPoint, distance_to_polyline};

/// Trecho mais curto que isto é arredondamento: não corta nem sobra.
const SLIVER: f32 = 1e-3;
/// Passos da busca do ponto mais perto e da beira do trecho: levam um segmento
/// de milhares de células abaixo da precisão do `f32`.
const STEPS: u8 = 40;

/// Um intervalo do eixo, em células a partir do primeiro ponto.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Span {
    pub(super) from: f32,
    pub(super) to: f32,
}

impl Span {
    pub(super) fn length(self) -> f32 {
        self.to - self.from
    }
}

/// Os trechos a menos de `width / 2` do caminho, em ordem e sem sobreposição.
pub(super) fn reached(axis: &Axis, path: &[WorldPoint], width: BrushWidth) -> Vec<Span> {
    let radius = width.get() / 2.0;
    let dot = (path.len() == 1).then_some(path);
    let pieces: Vec<&[WorldPoint]> = path.windows(2).chain(dot).collect();
    let mut spans = Vec::new();
    for &(start, segment) in axis.segments() {
        let near = pieces
            .iter()
            .filter(|piece| boxes_meet(segment, piece, radius));
        spans.extend(near.filter_map(|piece| {
            let inside = within(segment, piece, radius)?;
            Some(Span {
                from: start + inside.from,
                to: start + inside.to,
            })
        }));
    }
    merged(spans)
}

/// O descarte barato: as caixas do segmento e do pedaço do caminho se alcançam.
fn boxes_meet(segment: WallSegment, piece: &[WorldPoint], radius: f32) -> bool {
    let ends = [segment.start, segment.end];
    [WorldPoint::x, WorldPoint::y].into_iter().all(|axis| {
        let range = |points: &[WorldPoint]| {
            let values = points.iter().map(|&point| axis(point));
            values.fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), value| {
                (low.min(value), high.max(value))
            })
        };
        let ((low, high), (from, to)) = (range(&ends), range(piece));
        low <= to + radius && from <= high + radius
    })
}

/// O trecho do segmento a menos de `radius` do pedaço. A distância é convexa ao
/// longo do segmento, então é um intervalo só.
fn within(segment: WallSegment, piece: &[WorldPoint], radius: f32) -> Option<Span> {
    let length = segment.length();
    let (dx, dy) = (
        segment.end.x() - segment.start.x(),
        segment.end.y() - segment.start.y(),
    );
    let distance = |at: f32| {
        let point = segment.start.offset(dx * at / length, dy * at / length);
        point.map_or(f32::INFINITY, |point| distance_to_polyline(piece, point))
    };
    let seed = closest(&distance, length, radius)?;
    Some(Span {
        from: edge(&distance, 0.0, seed, radius),
        to: edge(&distance, length, seed, radius),
    })
}

/// A beira do trecho entre a ponta `end` e o ponto `seed`, que está dentro.
fn edge(distance: &impl Fn(f32) -> f32, end: f32, seed: f32, radius: f32) -> f32 {
    if distance(end) < radius {
        return end;
    }
    let (mut outside, mut inside) = (end, seed);
    for _ in 0..STEPS {
        let middle = f32::midpoint(outside, inside);
        if distance(middle) < radius {
            inside = middle;
        } else {
            outside = middle;
        }
    }
    inside
}

/// Um ponto de `0..=length` a menos de `radius`, por busca ternária no mínimo.
fn closest(distance: &impl Fn(f32) -> f32, length: f32, radius: f32) -> Option<f32> {
    let (mut low, mut high) = (0.0, length);
    for _ in 0..STEPS {
        let third = (high - low) / 3.0;
        let probes = [low, high, low + third, high - third];
        if let Some(&found) = probes.iter().find(|&&at| distance(at) < radius) {
            return Some(found);
        }
        if distance(probes[2]) <= distance(probes[3]) {
            high = probes[3];
        } else {
            low = probes[2];
        }
    }
    None
}

/// Os intervalos em ordem, juntando os que se tocam.
fn merged(mut spans: Vec<Span>) -> Vec<Span> {
    spans.sort_by(|a, b| a.from.total_cmp(&b.from));
    let mut joined: Vec<Span> = Vec::new();
    for span in spans {
        match joined.last_mut() {
            Some(last) if span.from <= last.to + SLIVER => last.to = last.to.max(span.to),
            _ => joined.push(span),
        }
    }
    joined.retain(|span| span.length() > SLIVER);
    joined
}

/// Os trechos de `spans` fora dos `holes`.
pub(super) fn subtract(mut spans: Vec<Span>, holes: &[Span]) -> Vec<Span> {
    for hole in holes {
        spans = (spans.into_iter())
            .flat_map(|span| {
                let before = Span {
                    from: span.from,
                    to: span.to.min(hole.from),
                };
                let after = Span {
                    from: span.from.max(hole.to),
                    to: span.to,
                };
                [before, after]
            })
            .filter(|span| span.length() > SLIVER)
            .collect();
    }
    spans
}

/// Se `span` divide mais que um fiapo com algum de `spans`.
pub(super) fn overlaps(spans: &[Span], span: Span) -> bool {
    (spans.iter()).any(|cut| cut.to.min(span.to) - cut.from.max(span.from) > SLIVER)
}

/// O que sobra de `0..length` sem os `removed` (em ordem). Na fechada, o resto
/// do fim e o do começo são um só, que dá a volta e passa de `length`.
pub(super) fn remaining(removed: &[Span], length: f32, closed: bool) -> Vec<Span> {
    let whole = Span {
        from: 0.0,
        to: length,
    };
    let mut left = subtract(vec![whole], removed);
    let wraps = closed
        && left.len() > 1
        && left.first().is_some_and(|span| span.from <= 0.0)
        && left.last().is_some_and(|span| span.to >= length);
    if wraps {
        let head = left.remove(0);
        if let Some(tail) = left.last_mut() {
            tail.to = length + head.to;
        }
    }
    left
}
