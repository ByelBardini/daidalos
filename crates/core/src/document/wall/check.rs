//! A conferência que [`Wall::new`](super::Wall::new) faz dos pontos e das aberturas.

use std::collections::HashSet;

use super::{FIT_TOLERANCE, WallError, opening_span, segments_of};
use crate::document::opening::{Opening, OpeningKind};
use crate::geometry::WorldPoint;

pub(super) fn check_points(points: &[WorldPoint], closed: bool) -> Result<(), WallError> {
    let count = points.len();
    if closed && count < 3 {
        return Err(WallError::ClosedTooFewPoints { count });
    }
    if count < 2 {
        return Err(WallError::TooFewPoints { count });
    }
    match segments_of(points, closed).position(|segment| segment.length() <= 0.0) {
        Some(segment) => Err(WallError::ZeroLengthSegment { segment }),
        None => Ok(()),
    }
}

pub(super) fn check_openings(
    points: &[WorldPoint],
    closed: bool,
    openings: &[Opening],
) -> Result<(), WallError> {
    let lengths: Vec<f32> = segments_of(points, closed)
        .map(|segment| segment.length())
        .collect();
    let mut seen = HashSet::new();
    for opening in openings {
        if !seen.insert(opening.id) {
            return Err(WallError::DuplicateOpeningId { id: opening.id });
        }
        check_looks(opening)?;
        check_fits(opening, &lengths)?;
    }
    check_overlaps(openings, &lengths)
}

/// O desenho é do tipo da abertura, e só porta abre.
fn check_looks(opening: &Opening) -> Result<(), WallError> {
    let (id, kind, sprite) = (opening.id, opening.kind, opening.sprite);
    if sprite.kind() != kind {
        return Err(WallError::SpriteOfAnotherKind {
            opening: id,
            kind,
            sprite,
        });
    }
    if opening.open && kind == OpeningKind::Window {
        return Err(WallError::OpenWindow { opening: id });
    }
    Ok(())
}

fn check_fits(opening: &Opening, lengths: &[f32]) -> Result<(), WallError> {
    let segment = opening.segment;
    let Some(&length) = lengths.get(segment) else {
        return Err(WallError::SegmentOutOfRange {
            segment,
            count: lengths.len(),
        });
    };
    let (start, end) = opening_span(opening, length);
    if start < -FIT_TOLERANCE || end > length + FIT_TOLERANCE {
        return Err(WallError::OpeningDoesNotFit {
            segment,
            length,
            needed: opening.width.get(),
        });
    }
    Ok(())
}

fn check_overlaps(openings: &[Opening], lengths: &[f32]) -> Result<(), WallError> {
    for (index, first) in openings.iter().enumerate() {
        for second in openings.iter().skip(index + 1) {
            if first.segment == second.segment && spans_overlap(first, second, lengths) {
                return Err(WallError::OverlappingOpenings {
                    segment: first.segment,
                    first: first.id,
                    second: second.id,
                });
            }
        }
    }
    Ok(())
}

fn spans_overlap(first: &Opening, second: &Opening, lengths: &[f32]) -> bool {
    let length = lengths.get(first.segment).copied().unwrap_or_default();
    let (first_start, first_end) = opening_span(first, length);
    let (second_start, second_end) = opening_span(second, length);
    first_start < second_end - FIT_TOLERANCE && second_start < first_end - FIT_TOLERANCE
}
