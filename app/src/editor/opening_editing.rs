//! A abertura selecionada, sem UI: as duas pontas (que mudam a largura), o
//! meio (que desliza pela parede e troca de segmento ou parede) e as mudanças
//! da barra (tipo, desenho, aberta e espelhos). Quem valida o encaixe é o core.

use daidalos_core::document::{
    Opening, OpeningId, OpeningWidth, SegmentFraction, Wall, WallId, WallSegment,
};
use daidalos_core::geometry::{WorldPoint, nearest_segment};

use crate::editor::camera::{Camera, ScreenPoint};
use crate::editor::opening_placing::OpeningEdit;
use crate::editor::wall_selection::{WALL_REACH_PX, WallSelection};

/// Até onde o meio arrastado pega outro segmento, em células.
const REACH_CELLS: f32 = 0.3;

/// Arraste menor que isto é só clique, em células.
const SLOP_CELLS: f32 = 0.1;

/// A menor e a maior largura que as pontas alcançam, em células.
const WIDTHS: (f32, f32) = (0.5, 4.0);

/// Uma ponta da abertura, na ordem do segmento.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpeningEnd {
    /// A ponta do lado do início do segmento.
    Low,
    /// A ponta do lado do fim.
    High,
}

/// A única abertura selecionada (sem parede junto) e a parede dela.
#[must_use]
pub fn handled_opening<'a>(
    walls: &'a [Wall],
    selected: &WallSelection,
) -> Option<(&'a Wall, &'a Opening)> {
    let [id] = selected.openings.as_slice() else {
        return None;
    };
    if !selected.walls.is_empty() {
        return None;
    }
    find(walls, *id)
}

fn find(walls: &[Wall], id: OpeningId) -> Option<(&Wall, &Opening)> {
    walls.iter().find_map(|wall| {
        let opening = wall.openings().iter().find(|opening| opening.id == id)?;
        Some((wall, opening))
    })
}

/// A distância de `point` desde o início do segmento, projetada na reta dele.
fn distance_along(segment: WallSegment, point: WorldPoint) -> f32 {
    let length = segment.length();
    let dx = (segment.end.x() - segment.start.x()) / length;
    let dy = (segment.end.y() - segment.start.y()) / length;
    (point.x() - segment.start.x()) * dx + (point.y() - segment.start.y()) * dy
}

/// As pontas `(início, fim)` do vão, em células ao longo do segmento.
fn span(segment: WallSegment, opening: &Opening) -> (f32, f32) {
    let center = opening.center.get() * segment.length();
    let half = opening.width.get() / 2.0;
    (center - half, center + half)
}

/// Os pontos das duas pontas no mundo: `[Low, High]`.
#[must_use]
pub fn end_points(wall: &Wall, opening: &Opening) -> Vec<WorldPoint> {
    let Some(segment) = wall.segments().nth(opening.segment) else {
        return Vec::new();
    };
    let (low, high) = span(segment, opening);
    let length = segment.length();
    let dx = (segment.end.x() - segment.start.x()) / length;
    let dy = (segment.end.y() - segment.start.y()) / length;
    [low, high]
        .into_iter()
        .filter_map(|along| segment.start.offset(dx * along, dy * along).ok())
        .collect()
}

/// A ponta a até [`WALL_REACH_PX`] pixels de `at`; a mais próxima.
#[must_use]
pub fn end_under(
    wall: &Wall,
    opening: &Opening,
    camera: Camera,
    at: ScreenPoint,
) -> Option<OpeningEnd> {
    let ends = [OpeningEnd::Low, OpeningEnd::High];
    let near = ends
        .into_iter()
        .zip(end_points(wall, opening))
        .filter_map(|(end, point)| {
            let handle = camera.world_to_screen(point).ok()?;
            let distance = (handle.x() - at.x()).hypot(handle.y() - at.y());
            (distance <= WALL_REACH_PX).then_some((end, distance))
        });
    near.min_by(|a, b| a.1.total_cmp(&b.1)).map(|found| found.0)
}

fn snapped(cells: f32, snap: bool) -> f32 {
    if snap {
        (cells * 2.0).round() / 2.0
    } else {
        cells
    }
}

/// O vão `(início, fim)` de `opening` posto no segmento.
fn placed(opening: &Opening, segment: (usize, f32), (low, high): (f32, f32)) -> Option<Opening> {
    let (index, length) = segment;
    Some(Opening {
        segment: index,
        center: SegmentFraction::new(f32::midpoint(low, high) / length).ok()?,
        width: OpeningWidth::new(high - low).ok()?,
        ..opening.clone()
    })
}

/// A ponta `end` levada a `along`: a outra fica; para em 0,5, em 4, no fim do
/// segmento e na abertura vizinha.
fn resized(
    wall: &Wall,
    opening: &Opening,
    end: OpeningEnd,
    (point, snap): (WorldPoint, bool),
) -> Option<Opening> {
    let segment = wall.segments().nth(opening.segment)?;
    let (low, high) = span(segment, opening);
    let along = distance_along(segment, point);
    let neighbors = wall
        .openings()
        .iter()
        .filter(|other| other.segment == opening.segment && other.id != opening.id)
        .map(|other| span(segment, other));
    let (fixed, sign, room) = match end {
        OpeningEnd::High => {
            let walls = neighbors.map(|other| other.0).filter(|&from| from >= low);
            let limit = walls.fold(segment.length(), f32::min);
            (low, 1.0, limit - low)
        }
        OpeningEnd::Low => {
            let walls = neighbors.map(|other| other.1).filter(|&to| to <= high);
            let limit = walls.fold(0.0, f32::max);
            (high, -1.0, high - limit)
        }
    };
    let widest = room.min(WIDTHS.1);
    if widest < WIDTHS.0 {
        return None;
    }
    let width = snapped((along - fixed) * sign, snap).clamp(WIDTHS.0, widest);
    let moved = fixed + sign * width;
    let ends = (fixed.min(moved), fixed.max(moved));
    placed(opening, (opening.segment, segment.length()), ends)
}

/// O que o arraste faz.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Grip {
    Resize(OpeningEnd),
    /// `offset`: do centro ao ponto agarrado, ao longo do segmento.
    Slide {
        offset: f32,
    },
}

/// O arraste de uma abertura: guarda o último encaixe válido.
#[derive(Debug, Clone, PartialEq)]
pub struct OpeningDrag {
    walls: Vec<Wall>,
    id: OpeningId,
    grip: Grip,
    start: WorldPoint,
    changed: Vec<Wall>,
    refused: bool,
}

impl OpeningDrag {
    /// Agarra a abertura `id` em `point`: pela ponta `end` ou pelo meio.
    #[must_use]
    pub fn new(
        walls: Vec<Wall>,
        id: OpeningId,
        end: Option<OpeningEnd>,
        point: WorldPoint,
    ) -> Option<Self> {
        let (wall, opening) = find(&walls, id)?;
        let segment = wall.segments().nth(opening.segment)?;
        let grip = end.map_or_else(
            || Grip::Slide {
                offset: distance_along(segment, point) - opening.center.get() * segment.length(),
            },
            Grip::Resize,
        );
        Some(Self {
            walls,
            id,
            grip,
            start: point,
            changed: Vec::new(),
            refused: false,
        })
    }

    /// O cursor foi a `point`.
    pub fn drag(&mut self, point: WorldPoint, snap: bool) {
        let still = (point.x() - self.start.x()).hypot(point.y() - self.start.y()) < SLOP_CELLS;
        if still && self.changed.is_empty() {
            return;
        }
        let next = match self.grip {
            Grip::Resize(end) => self.resize(end, (point, snap)),
            Grip::Slide { offset } => self.slide(offset, (point, snap)),
        };
        self.refused = next.is_none();
        if let Some(changed) = next {
            self.changed = changed;
        }
    }

    fn resize(&self, end: OpeningEnd, to: (WorldPoint, bool)) -> Option<Vec<Wall>> {
        let (wall, opening) = find(&self.walls, self.id)?;
        let next = resized(wall, opening, end, to)?;
        Some(vec![wall.with_opening_replaced(self.id, next).ok()?])
    }

    /// Onde a abertura está na prévia: a parede e o segmento.
    fn current(&self) -> Option<(WallId, usize)> {
        let previewed = find(&self.changed, self.id);
        let (wall, opening) = previewed.or_else(|| find(&self.walls, self.id))?;
        Some((wall.id(), opening.segment))
    }

    fn slide(&self, offset: f32, (point, snap): (WorldPoint, bool)) -> Option<Vec<Wall>> {
        let (home, opening) = find(&self.walls, self.id)?;
        let near = nearest_segment(&self.walls, point, REACH_CELLS)
            .and_then(|hit| Some((self.walls.get(hit.wall_index)?.id(), hit.segment)));
        let (target, index) = near.or_else(|| self.current())?;
        let target = self.walls.iter().find(|wall| wall.id() == target)?;
        let segment = target.segments().nth(index)?;
        let same = target.id() == home.id() && index == opening.segment;
        let grabbed = if same { offset } else { 0.0 };
        let half = opening.width.get() / 2.0;
        let highest = segment.length() - half;
        if highest < half {
            return None;
        }
        let center = snapped(distance_along(segment, point) - grabbed, snap).clamp(half, highest);
        let ends = (center - half, center + half);
        let next = placed(opening, (index, segment.length()), ends)?;
        if target.id() == home.id() {
            return Some(vec![home.with_opening_replaced(self.id, next).ok()?]);
        }
        let left = home.with_opening_removed(self.id).ok()?;
        Some(vec![left, target.with_opening_added(next).ok()?])
    }

    /// As paredes que a prévia muda (vazio: nada mudou ainda).
    #[must_use]
    pub fn preview(&self) -> &[Wall] {
        &self.changed
    }

    /// Soltar: as paredes novas; sem mudança ou num lugar onde não cabe,
    /// `None`.
    #[must_use]
    pub fn release(self) -> Option<Vec<Wall>> {
        let changed = !self.refused && self.changed.iter().any(|wall| !self.walls.contains(wall));
        changed.then_some(self.changed)
    }
}

/// A parede com a mudança `edit` na abertura `id`; sem a abertura ou sem nada
/// a mudar, `None`.
#[must_use]
pub fn with_edit(walls: &[Wall], id: OpeningId, edit: OpeningEdit) -> Option<Wall> {
    let (wall, opening) = find(walls, id)?;
    let next = edit.applied(opening);
    if next == *opening {
        return None;
    }
    wall.with_opening_replaced(id, next).ok()
}

#[cfg(test)]
mod tests;
