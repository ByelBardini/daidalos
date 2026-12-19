//! A Selecionar numa camada de Paredes, sem UI: o que está sob o cursor
//! (parede ou abertura), o gesto de mover e a caixa, e os comandos de apagar e
//! repintar. Cada gesto vira um passo de undo.

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{LayerId, Opening, OpeningId, Wall, WallId};
use daidalos_core::geometry::{WorldError, WorldPoint, WorldRect, nearest_segment};

use crate::editor::frame::{WallStyle, WallStyleEdit};
use crate::editor::grouping::{clicked, whole};
use crate::editor::selection_gesture::moved_delta;

/// Folga do clique além da meia espessura, em pixels de tela.
pub const WALL_REACH_PX: f32 = 6.0;

/// As paredes e as aberturas selecionadas na camada ativa.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::wall_selection::WallSelection;
///
/// assert!(WallSelection::default().is_empty());
/// ```
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WallSelection {
    /// As paredes.
    pub walls: Vec<WallId>,
    /// As portas e janelas.
    pub openings: Vec<OpeningId>,
}

impl WallSelection {
    /// Nada selecionado.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.walls.is_empty() && self.openings.is_empty()
    }

    /// Esquece o que não está mais em `walls`.
    pub fn retain_in(&mut self, walls: &[Wall]) {
        self.walls
            .retain(|id| walls.iter().any(|wall| wall.id() == *id));
        self.openings.retain(|id| {
            let mut openings = walls.iter().flat_map(Wall::openings);
            openings.any(|opening| opening.id == *id)
        });
    }

    fn contains(&self, pick: WallPick) -> bool {
        match pick {
            WallPick::Wall(id) => self.walls.contains(&id),
            WallPick::Opening(id) => self.openings.contains(&id),
        }
    }

    /// A seleção depois do clique em `pick`; `None` quando ela não muda. A
    /// parede agrupada leva o grupo; a abertura vai sozinha.
    fn clicked_on(&self, walls: &[Wall], pick: WallPick, shift: bool) -> Option<Self> {
        if !shift && self.contains(pick) {
            return None;
        }
        let mut next = if shift { self.clone() } else { Self::default() };
        match pick {
            WallPick::Wall(id) => next.walls = clicked(walls, &next.walls, id, shift)?,
            WallPick::Opening(id) => toggle(&mut next.openings, id),
        }
        Some(next)
    }
}

fn toggle<T: PartialEq + Copy>(list: &mut Vec<T>, item: T) {
    if list.contains(&item) {
        list.retain(|kept| *kept != item);
    } else {
        list.push(item);
    }
}

/// O que está sob o cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WallPick {
    /// O corpo de uma parede.
    Wall(WallId),
    /// Uma porta ou janela (vence a parede sob ela).
    Opening(OpeningId),
}

/// A parede ou abertura em `point`, a até meia espessura mais `margin`
/// células; no empate, a de cima.
#[must_use]
pub fn pick_at(walls: &[Wall], point: WorldPoint, margin: f32) -> Option<WallPick> {
    let hits = walls.iter().rev().filter_map(|wall| {
        let reach = wall.thickness().get() / 2.0 + margin;
        let hit = nearest_segment(std::slice::from_ref(wall), point, reach)?;
        Some((wall, hit))
    });
    let (wall, hit) = hits.min_by(|a, b| a.1.distance.total_cmp(&b.1.distance))?;
    let length = wall.segments().nth(hit.segment)?.length();
    let along = hit.fraction.get() * length;
    let under = |opening: &&Opening| {
        let from_center = (opening.center.get() * length - along).abs();
        opening.segment == hit.segment && from_center <= opening.width.get() / 2.0
    };
    let opening = wall.openings().iter().find(under);
    Some(opening.map_or(WallPick::Wall(wall.id()), |found| {
        WallPick::Opening(found.id)
    }))
}

/// A caixa da parede, com meia espessura de folga.
///
/// # Errors
///
/// [`WorldError`] quando a folga sai do mundo.
pub fn wall_bounds(wall: &Wall) -> Result<Option<WorldRect>, WorldError> {
    let half = wall.thickness().get() / 2.0;
    let mut bounds: Option<WorldRect> = None;
    for point in wall.points() {
        let around =
            WorldRect::from_corners(point.offset(-half, -half)?, point.offset(half, half)?);
        bounds = Some(bounds.map_or(around, |whole| whole.union(around)));
    }
    Ok(bounds)
}

/// A caixa da abertura, ou `None` se o segmento não existe.
fn opening_bounds(wall: &Wall, opening: &Opening) -> Result<Option<WorldRect>, WorldError> {
    let points = wall.points();
    let start = points.get(opening.segment);
    let end = points.get((opening.segment + 1) % points.len());
    let (Some(start), Some(end)) = (start, end) else {
        return Ok(None);
    };
    let (dx, dy) = (end.x() - start.x(), end.y() - start.y());
    let length = dx.hypot(dy);
    let half = opening.width.get() / 2.0 / length;
    let at = |fraction: f32| start.offset(dx * fraction, dy * fraction);
    let (from, to) = (
        at(opening.center.get() - half)?,
        at(opening.center.get() + half)?,
    );
    let pad = wall.thickness().get() / 2.0;
    let near = WorldRect::from_corners(from.offset(-pad, -pad)?, from.offset(pad, pad)?);
    let far = WorldRect::from_corners(to.offset(-pad, -pad)?, to.offset(pad, pad)?);
    Ok(Some(near.union(far)))
}

/// A união das caixas do que está selecionado; nada → `None`.
#[must_use]
pub fn selection_bounds(walls: &[Wall], selected: &WallSelection) -> Option<WorldRect> {
    let mut boxes = Vec::new();
    for wall in walls {
        if selected.walls.contains(&wall.id()) {
            boxes.extend(wall_bounds(wall).ok().flatten());
        }
        let chosen = wall.openings().iter();
        for opening in chosen.filter(|opening| selected.openings.contains(&opening.id)) {
            boxes.extend(opening_bounds(wall, opening).ok().flatten());
        }
    }
    boxes.into_iter().reduce(WorldRect::union)
}

/// O gesto em curso numa camada de Paredes.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum WallGesture {
    /// Nenhum.
    #[default]
    Idle,
    /// Arrastando as paredes selecionadas.
    Moving {
        /// Onde o botão desceu.
        start: WorldPoint,
        /// Quanto andaram.
        delta: (f32, f32),
    },
    /// Caixa de seleção.
    Boxing {
        /// Onde o botão desceu.
        start: WorldPoint,
        /// O canto sob o cursor.
        end: WorldPoint,
        /// Com Shift, soma ao que já está.
        additive: bool,
    },
}

/// O que soltar o botão pede.
#[derive(Debug, Clone, PartialEq)]
pub enum WallRelease {
    /// Mover as paredes.
    Command(EditCommand),
    /// Trocar a seleção (a caixa).
    Select(WallSelection),
}

impl WallGesture {
    /// O botão desceu em `point`: o gesto que começa e, se mudou, a seleção.
    #[must_use]
    pub fn press(
        walls: &[Wall],
        selected: &WallSelection,
        (point, margin): (WorldPoint, f32),
        shift: bool,
    ) -> (Self, Option<WallSelection>) {
        let Some(pick) = pick_at(walls, point, margin) else {
            let cleared = (!shift && !selected.is_empty()).then(WallSelection::default);
            let boxing = Self::Boxing {
                start: point,
                end: point,
                additive: shift,
            };
            return (boxing, cleared);
        };
        let next = selected.clicked_on(walls, pick, shift);
        let stays = next.as_ref().unwrap_or(selected).contains(pick);
        let gesture = match pick {
            WallPick::Wall(_) if stays => Self::Moving {
                start: point,
                delta: (0.0, 0.0),
            },
            _ => Self::Idle,
        };
        (gesture, next)
    }

    /// O cursor foi a `point`.
    ///
    /// # Errors
    ///
    /// [`WorldError`] quando o deslocamento sai do mundo.
    pub fn drag(&mut self, point: WorldPoint, snap: bool) -> Result<(), WorldError> {
        match self {
            Self::Idle => {}
            Self::Moving { start, delta } => *delta = moved_delta(*start, point, snap)?,
            Self::Boxing { end, .. } => *end = point,
        }
        Ok(())
    }

    /// A caixa em arraste.
    #[must_use]
    pub fn marquee(&self) -> Option<WorldRect> {
        match *self {
            Self::Boxing { start, end, .. } => Some(WorldRect::from_corners(start, end)),
            Self::Idle | Self::Moving { .. } => None,
        }
    }

    /// As paredes selecionadas já deslocadas; sem movimento, `None`.
    #[must_use]
    pub fn preview(&self, walls: &[Wall], selected: &WallSelection) -> Option<Vec<Wall>> {
        let Self::Moving {
            delta: (dx, dy), ..
        } = *self
        else {
            return None;
        };
        if dx == 0.0 && dy == 0.0 {
            return None;
        }
        let moved: Option<Vec<Wall>> = walls
            .iter()
            .filter(|wall| selected.walls.contains(&wall.id()))
            .map(|wall| wall.translated(dx, dy).ok())
            .collect();
        moved.filter(|moved| !moved.is_empty())
    }

    /// O botão subiu.
    #[must_use]
    pub fn release(
        &self,
        layer: LayerId,
        walls: &[Wall],
        selected: &WallSelection,
    ) -> Option<WallRelease> {
        if let Self::Boxing {
            start,
            end,
            additive,
        } = *self
        {
            let area = WorldRect::from_corners(start, end);
            return boxed(walls, selected, area, additive).map(WallRelease::Select);
        }
        let walls = self.preview(walls, selected)?;
        Some(WallRelease::Command(EditCommand::ReplaceWalls {
            layer,
            walls,
        }))
    }
}

fn boxed(
    walls: &[Wall],
    selected: &WallSelection,
    area: WorldRect,
    additive: bool,
) -> Option<WallSelection> {
    if area.width() == 0.0 && area.height() == 0.0 {
        return None;
    }
    let mut next = if additive {
        selected.clone()
    } else {
        WallSelection::default()
    };
    let touches = |wall: &&Wall| {
        let bounds = wall_bounds(wall).ok().flatten();
        bounds.is_some_and(|bounds| bounds.intersects(area))
    };
    for wall in walls.iter().filter(touches) {
        if !next.walls.contains(&wall.id()) {
            next.walls.push(wall.id());
        }
    }
    next.walls = whole(walls, next.walls);
    Some(next)
}

/// Apaga o selecionado: as paredes e, nas que ficam, as aberturas. Um comando
/// só (um passo de undo); nada selecionado → `None`.
#[must_use]
pub fn remove_wall_selection(
    layer: LayerId,
    walls: &[Wall],
    selected: &WallSelection,
) -> Option<EditCommand> {
    let trimmed: Vec<Wall> = walls
        .iter()
        .filter(|wall| !selected.walls.contains(&wall.id()))
        .filter_map(|wall| without_openings(wall, &selected.openings))
        .collect();
    let mut commands = Vec::new();
    if !trimmed.is_empty() {
        let walls = trimmed;
        commands.push(EditCommand::ReplaceWalls { layer, walls });
    }
    if !selected.walls.is_empty() {
        let ids = selected.walls.clone();
        commands.push(EditCommand::RemoveWalls { layer, ids });
    }
    match commands.len() {
        0 | 1 => commands.pop(),
        _ => Some(EditCommand::Batch(commands)),
    }
}

/// A parede sem as aberturas de `ids`; `None` se nenhuma é dela.
fn without_openings(wall: &Wall, ids: &[OpeningId]) -> Option<Wall> {
    let mine: Vec<OpeningId> = wall
        .openings()
        .iter()
        .map(|opening| opening.id)
        .filter(|id| ids.contains(id))
        .collect();
    if mine.is_empty() {
        return None;
    }
    mine.into_iter()
        .try_fold(wall.clone(), |wall, id| wall.with_opening_removed(id))
        .ok()
}

/// As paredes selecionadas e o estilo que a barra mostra (o da primeira).
#[derive(Debug, Clone, PartialEq)]
pub struct SelectedWalls {
    /// As paredes, de baixo para cima.
    pub walls: Vec<Wall>,
    /// O estilo mostrado.
    pub style: WallStyle,
    /// As espessuras diferem.
    pub mixed_thickness: bool,
    /// As pinturas diferem.
    pub mixed_paint: bool,
}

impl SelectedWalls {
    /// As de `walls` que estão em `selected`; nenhuma → `None`.
    #[must_use]
    pub fn of(walls: &[Wall], selected: &WallSelection) -> Option<Self> {
        let walls: Vec<Wall> = walls
            .iter()
            .filter(|wall| selected.walls.contains(&wall.id()))
            .cloned()
            .collect();
        let first = walls.first()?;
        let style = WallStyle {
            thickness: first.thickness(),
            paint: first.paint().clone(),
        };
        let mixed_thickness = walls.iter().any(|wall| wall.thickness() != style.thickness);
        let mixed_paint = walls.iter().any(|wall| *wall.paint() != style.paint);
        Some(Self {
            walls,
            style,
            mixed_thickness,
            mixed_paint,
        })
    }

    /// Troca só o que `edit` mexe em cada parede: um passo para todas.
    #[must_use]
    pub fn restyle(&self, layer: LayerId, edit: &WallStyleEdit) -> Option<EditCommand> {
        let restyled = |wall: &Wall| {
            let current = WallStyle {
                thickness: wall.thickness(),
                paint: wall.paint().clone(),
            };
            let next = current.edited(edit.clone());
            wall.with_style(next.thickness, next.paint).ok()
        };
        let walls: Option<Vec<Wall>> = self.walls.iter().map(restyled).collect();
        walls.map(|walls| EditCommand::ReplaceWalls { layer, walls })
    }
}

#[cfg(test)]
mod tests;
