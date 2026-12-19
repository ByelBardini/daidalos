//! A porta ou janela colocada por arraste, sem UI: o cursor perto de um
//! segmento mostra a prévia encaixada, apertar prende o segmento, arrastar ao
//! longo dele escolhe a largura e soltar entrega o vão. O encaixe e a recusa
//! (vão sobre outro, segmento curto) são do core.

use daidalos_core::document::{
    OpeningId, OpeningKind, OpeningSpan, OpeningWidth, Wall, WallId, WallSegment,
};
use daidalos_core::geometry::{WorldPoint, nearest_segment};
use uuid::Uuid;

mod choice;

pub use choice::{OpeningChoice, OpeningEdit};

/// Até onde o cursor "pega" um segmento, em células.
const REACH_CELLS: f32 = 0.5;

/// O menor vão: o que o cursor parado mostra e o clique coloca, em células.
const SMALLEST_CELLS: f32 = 0.5;

/// O vão no mundo, para desenhar a prévia.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OpeningPreview {
    /// Uma ponta do vão.
    pub start: WorldPoint,
    /// A outra ponta.
    pub end: WorldPoint,
    /// A espessura da parede, em células.
    pub thickness: f32,
    /// A largura do vão, em células.
    pub width: f32,
}

/// O vão pronto para entrar na parede `wall`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OpeningPlacement {
    /// A parede.
    pub wall: WallId,
    /// O segmento, o centro e a largura.
    pub span: OpeningSpan,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Fit {
    span: OpeningSpan,
    preview: OpeningPreview,
}

/// O segmento mirado; sem encaixe quando o vão não cabe ali.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aim {
    wall: WallId,
    segment: usize,
    anchor: f32,
    fit: Option<Fit>,
}

/// O gesto da ferramenta Porta/Janela.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::opening_placing::OpeningDraft;
///
/// let mut draft = OpeningDraft::default();
/// assert_eq!(draft.release(), None);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum OpeningDraft {
    /// Nenhuma parede sob o cursor.
    #[default]
    Idle,
    /// Cursor sobre um segmento.
    Hover(Aim),
    /// Botão segurado: o segmento do início vale até soltar.
    Dragging(Aim),
}

impl OpeningDraft {
    /// O cursor foi a `point`: mira o segmento mais próximo ou, arrastando,
    /// estica o vão no segmento do início. `snap` encaixa em meias células.
    pub fn moved(&mut self, walls: &[Wall], point: WorldPoint, snap: bool) {
        *self = match *self {
            Self::Dragging(aim) => Self::Dragging(stretched(aim, walls, point, snap)),
            Self::Idle | Self::Hover(_) => {
                aim_at(walls, point, snap).map_or(Self::Idle, Self::Hover)
            }
        };
    }

    /// O botão desceu: prende o segmento mirado.
    pub fn press(&mut self) {
        if let Self::Hover(aim) = *self {
            *self = Self::Dragging(aim);
        }
    }

    /// O botão subiu: o vão arrastado, se cabe.
    pub fn release(&mut self) -> Option<OpeningPlacement> {
        let Self::Dragging(aim) = *self else {
            return None;
        };
        *self = Self::Idle;
        aim.fit.map(|fit| OpeningPlacement {
            wall: aim.wall,
            span: fit.span,
        })
    }

    /// O vão que o clique ou o fim do arraste colocaria, quando cabe.
    #[must_use]
    pub fn placement(&self) -> Option<OpeningPlacement> {
        match self {
            Self::Idle => None,
            Self::Hover(aim) | Self::Dragging(aim) => aim.fit.map(|fit| OpeningPlacement {
                wall: aim.wall,
                span: fit.span,
            }),
        }
    }

    /// A prévia do vão, quando ele cabe.
    #[must_use]
    pub fn preview(&self) -> Option<OpeningPreview> {
        match self {
            Self::Idle => None,
            Self::Hover(aim) | Self::Dragging(aim) => aim.fit.map(|fit| fit.preview),
        }
    }

    /// Há um arraste em curso.
    #[must_use]
    pub const fn is_dragging(&self) -> bool {
        matches!(self, Self::Dragging(_))
    }
}

/// Por que a largura dada não entra sob o ponto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PlaceRefusal {
    /// Nenhum segmento ao alcance.
    NoWall,
    /// O vão não cabe no segmento ou cai sobre outro.
    NoRoom,
}

/// O encaixe da ferramenta com a largura já escolhida (colar): o vão vai
/// centrado no ponto do segmento sob `at` e desliza para não sair dele. `snap`
/// leva o começo a meia célula sem mudar a largura.
pub(crate) fn place_width(
    walls: &[Wall],
    at: WorldPoint,
    width: OpeningWidth,
    snap: bool,
) -> Result<OpeningPlacement, PlaceRefusal> {
    let hit = nearest_segment(walls, at, REACH_CELLS).ok_or(PlaceRefusal::NoWall)?;
    let wall = walls.get(hit.wall_index).ok_or(PlaceRefusal::NoWall)?;
    let segment = wall.segments().nth(hit.segment);
    let length = segment.ok_or(PlaceRefusal::NoWall)?.length();
    let width = width.get();
    if width > length {
        return Err(PlaceRefusal::NoRoom);
    }
    let centered = hit.fraction.get() * length - width / 2.0;
    let start = if snap {
        (centered / SMALLEST_CELLS).round() * SMALLEST_CELLS
    } else {
        centered
    };
    let low = start.min(length - width).max(0.0);
    let fit = fit(wall, hit.segment, (low, low + width), false);
    fit.map(|fit| OpeningPlacement {
        wall: wall.id(),
        span: fit.span,
    })
    .ok_or(PlaceRefusal::NoRoom)
}

fn aim_at(walls: &[Wall], point: WorldPoint, snap: bool) -> Option<Aim> {
    let hit = nearest_segment(walls, point, REACH_CELLS)?;
    let wall = walls.get(hit.wall_index)?;
    let segment = wall.segments().nth(hit.segment)?;
    let anchor = hit.fraction.get() * segment.length();
    Some(Aim {
        wall: wall.id(),
        segment: hit.segment,
        anchor,
        fit: fit(
            wall,
            hit.segment,
            drag_ends(segment.length(), (anchor, anchor), snap),
            snap,
        ),
    })
}

fn stretched(aim: Aim, walls: &[Wall], point: WorldPoint, snap: bool) -> Aim {
    let wall = walls.iter().find(|wall| wall.id() == aim.wall);
    let fit = wall.and_then(|wall| {
        let segment = wall.segments().nth(aim.segment)?;
        let along = distance_along(segment, point);
        let ends = drag_ends(segment.length(), (aim.anchor, along), snap);
        fit(wall, aim.segment, ends, snap)
    });
    Aim { fit, ..aim }
}

/// As pontas do vão: começa na meia célula sob o ponto apertado (sem snap,
/// centrada nele) e se estica até o cursor, para qualquer lado.
fn drag_ends(length: f32, (anchor, along): (f32, f32), snap: bool) -> (f32, f32) {
    let start = if snap {
        (anchor / SMALLEST_CELLS).floor() * SMALLEST_CELLS
    } else {
        anchor - SMALLEST_CELLS / 2.0
    };
    let low = start.min(length - SMALLEST_CELLS).max(0.0);
    let high = low + SMALLEST_CELLS;
    if along < low {
        return (high, along);
    }
    (low, along.max(high))
}

/// A projeção de `point` sobre a reta do segmento, em células desde o início.
fn distance_along(segment: WallSegment, point: WorldPoint) -> f32 {
    let (dx, dy) = direction(segment);
    (point.x() - segment.start.x()) * dx + (point.y() - segment.start.y()) * dy
}

fn direction(segment: WallSegment) -> (f32, f32) {
    let length = segment.length();
    let dx = segment.end.x() - segment.start.x();
    let dy = segment.end.y() - segment.start.y();
    (dx / length, dy / length)
}

fn fit(wall: &Wall, segment: usize, (from, to): (f32, f32), snap: bool) -> Option<Fit> {
    let span = OpeningSpan::from_drag(wall, segment, from, to, snap)?;
    // A parede é quem recusa vão sobre vão; o id e o tipo aqui não importam.
    let probe = span.into_opening(OpeningId::from_uuid(Uuid::nil()), OpeningKind::Door);
    wall.with_opening_added(probe).ok()?;
    let preview = preview(wall, span)?;
    Some(Fit { span, preview })
}

fn preview(wall: &Wall, span: OpeningSpan) -> Option<OpeningPreview> {
    let segment = wall.segments().nth(span.segment)?;
    let (dx, dy) = direction(segment);
    let width = span.width.get();
    let low = span.center.get() * segment.length() - width / 2.0;
    let at = |along: f32| segment.start.offset(dx * along, dy * along).ok();
    Some(OpeningPreview {
        start: at(low)?,
        end: at(low + width)?,
        thickness: wall.thickness().get(),
        width,
    })
}

#[cfg(test)]
mod tests;
