//! A ferramenta Selecionar numa camada de Iluminação, sem UI: o clique pega a
//! luz pelo marcador antes da área, Shift soma ou tira, arrastar move luzes e
//! áreas juntas, as 8 alças redimensionam áreas e o arraste no vazio seleciona
//! em caixa. A conta do arraste e das alças é a do [`SelectionGesture`] das
//! formas; mover e redimensionar viram um passo de undo só.

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{AreaId, LayerId, LightArea, LightId, PointLight};
use daidalos_core::geometry::{ShapeError, ShapeGeometry, WorldError, WorldPoint, WorldRect};

use crate::editor::camera::{Camera, ScreenPoint};
use crate::editor::selection_gesture::{
    HANDLE_REACH_PX, SelectionCursor, SelectionGesture, SelectionHandle,
};

mod edit;
#[cfg(test)]
mod tests;

pub use edit::{
    AreaEdit, AreaMix, LightEdit, LightMix, LightingAction, restyled_areas, restyled_lights,
};

/// Até quantos pixels de tela do centro da luz o clique pega o marcador dela.
const MARKER_REACH_PX: f32 = 8.0;

/// As luzes e áreas selecionadas.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::light_selection::LightingPick;
///
/// assert!(LightingPick::default().is_empty());
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LightingPick {
    /// Os pontos de luz.
    pub lights: Vec<LightId>,
    /// As áreas.
    pub areas: Vec<AreaId>,
}

/// O que está sob o cursor.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::light_selection::{LightingHit, LightingPick};
/// use daidalos_core::document::LightId;
/// use uuid::Uuid;
///
/// let hit = LightingHit::Light(LightId::from_uuid(Uuid::nil()));
/// assert!(!LightingPick::default().contains(hit));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LightingHit {
    /// Um ponto de luz.
    Light(LightId),
    /// Uma área.
    Area(AreaId),
}

fn toggle<T: Copy + PartialEq>(ids: &mut Vec<T>, id: T) {
    if ids.contains(&id) {
        ids.retain(|other| *other != id);
    } else {
        ids.push(id);
    }
}

impl LightingPick {
    /// Nada selecionado.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.lights.is_empty() && self.areas.is_empty()
    }

    /// Se `hit` está selecionado.
    #[must_use]
    pub fn contains(&self, hit: LightingHit) -> bool {
        match hit {
            LightingHit::Light(id) => self.lights.contains(&id),
            LightingHit::Area(id) => self.areas.contains(&id),
        }
    }

    /// A seleção depois do clique em `hit`; `None` quando ela não muda.
    fn clicked(&self, hit: LightingHit, shift: bool) -> Option<Self> {
        if !shift && self.contains(hit) {
            return None;
        }
        let mut next = if shift { self.clone() } else { Self::default() };
        match hit {
            LightingHit::Light(id) => toggle(&mut next.lights, id),
            LightingHit::Area(id) => toggle(&mut next.areas, id),
        }
        Some(next)
    }
}

/// As luzes e áreas da camada ativa e o que está selecionado.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::light_selection::{LightingLayerSelection, LightingPick};
///
/// let none = LightingPick::default();
/// let empty = LightingLayerSelection { lights: &[], areas: &[], selected: &none };
/// assert_eq!(empty.area_bounds(), None);
/// ```
#[derive(Debug, Clone, Copy)]
pub struct LightingLayerSelection<'a> {
    /// Os pontos de luz, na ordem de desenho.
    pub lights: &'a [PointLight],
    /// As áreas, na ordem de desenho.
    pub areas: &'a [LightArea],
    /// O que está selecionado.
    pub selected: &'a LightingPick,
}

impl<'a> LightingLayerSelection<'a> {
    /// Os pontos de luz selecionados.
    pub fn chosen_lights(self) -> impl Iterator<Item = &'a PointLight> {
        self.lights
            .iter()
            .filter(move |light| self.selected.lights.contains(&light.id))
    }

    /// As áreas selecionadas.
    pub fn chosen_areas(self) -> impl Iterator<Item = &'a LightArea> {
        self.areas
            .iter()
            .filter(move |area| self.selected.areas.contains(&area.id))
    }

    /// A união das caixas das áreas selecionadas.
    #[must_use]
    pub fn area_bounds(self) -> Option<WorldRect> {
        self.chosen_areas()
            .map(|area| area.geometry.bounds())
            .reduce(WorldRect::union)
    }

    /// A luz cujo marcador está sob `at`; sem ela, a área de cima sob o ponto.
    #[must_use]
    pub fn hit_at(self, camera: Camera, at: ScreenPoint) -> Option<LightingHit> {
        let marked = |light: &&PointLight| {
            camera.world_to_screen(light.position).is_ok_and(|screen| {
                (screen.x() - at.x()).hypot(screen.y() - at.y()) <= MARKER_REACH_PX
            })
        };
        if let Some(light) = self.lights.iter().rev().find(marked) {
            return Some(LightingHit::Light(light.id));
        }
        let point = camera.screen_to_world(at).ok()?;
        let area = self.areas.iter().rev();
        let area = area
            .into_iter()
            .find(|area| area.geometry.contains(point))?;
        Some(LightingHit::Area(area.id))
    }

    /// A alça da caixa das áreas sob `at`. Com luz na seleção não há alças:
    /// luz não se redimensiona.
    #[must_use]
    pub fn handle_under(self, camera: Camera, at: ScreenPoint) -> Option<SelectionHandle> {
        if !self.selected.lights.is_empty() {
            return None;
        }
        let bounds = self.area_bounds()?;
        let distance = |handle: SelectionHandle| {
            let world = handle.position(bounds).ok()?;
            let screen = camera.world_to_screen(world).ok()?;
            Some((screen.x() - at.x()).hypot(screen.y() - at.y()))
        };
        SelectionHandle::ALL
            .into_iter()
            .filter_map(|handle| distance(handle).map(|px| (handle, px)))
            .filter(|&(_, px)| px <= HANDLE_REACH_PX)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(handle, _)| handle)
    }

    /// O cursor parado em `at`: alça → redimensionar; item selecionado → mover.
    #[must_use]
    pub fn hover_cursor(self, camera: Camera, at: ScreenPoint) -> Option<SelectionCursor> {
        if let Some(handle) = self.handle_under(camera, at) {
            return Some(SelectionCursor::Resize(handle));
        }
        let hit = self.hit_at(camera, at)?;
        self.selected.contains(hit).then_some(SelectionCursor::Move)
    }

    /// A caixa de seleção: luzes dentro dela e áreas que ela toca; `additive`
    /// soma à seleção de antes.
    fn boxed(self, region: WorldRect, additive: bool) -> LightingPick {
        let mut next = if additive {
            self.selected.clone()
        } else {
            LightingPick::default()
        };
        let lights = self
            .lights
            .iter()
            .filter(|light| region.contains(light.position));
        for light in lights {
            if !next.lights.contains(&light.id) {
                next.lights.push(light.id);
            }
        }
        let areas = self.areas.iter();
        for area in areas.filter(|area| area.geometry.bounds().intersects(region)) {
            if !next.areas.contains(&area.id) {
                next.areas.push(area.id);
            }
        }
        next
    }
}

/// As luzes e áreas que um gesto ou a barra mudou.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::light_selection::LightingChange;
/// use daidalos_core::document::LayerId;
///
/// assert_eq!(LightingChange::default().command(LayerId::FOURTH), None);
/// ```
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LightingChange {
    /// Os pontos de luz novos.
    pub lights: Vec<PointLight>,
    /// As áreas novas.
    pub areas: Vec<LightArea>,
}

impl LightingChange {
    /// O comando que troca os itens na camada `layer`; sem mudança, `None`.
    #[must_use]
    pub fn command(self, layer: LayerId) -> Option<EditCommand> {
        let Self { lights, areas } = self;
        let lights = (!lights.is_empty()).then_some(EditCommand::ReplaceLights { layer, lights });
        let areas = (!areas.is_empty()).then_some(EditCommand::ReplaceAreas { layer, areas });
        one_step(lights.into_iter().chain(areas).collect())
    }
}

/// Os comandos como um passo de undo só.
fn one_step(mut commands: Vec<EditCommand>) -> Option<EditCommand> {
    match commands.len() {
        0 | 1 => commands.pop(),
        _ => Some(EditCommand::Batch(commands)),
    }
}

/// O que um mover não pode fazer: sair do mundo representável.
#[derive(Debug, thiserror::Error)]
enum OutOfWorld {
    #[error(transparent)]
    Point(#[from] WorldError),
    #[error(transparent)]
    Shape(#[from] ShapeError),
}

/// O que soltar o botão faz.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::light_selection::{LightingPick, LightingRelease};
///
/// let release = LightingRelease::Select(LightingPick::default());
/// assert!(matches!(release, LightingRelease::Select(pick) if pick.is_empty()));
/// ```
#[derive(Debug, Clone, PartialEq)]
pub enum LightingRelease {
    /// A seleção da caixa.
    Select(LightingPick),
    /// Mover ou redimensionar.
    Command(EditCommand),
}

/// O gesto em curso.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::light_selection::LightingGesture;
///
/// assert!(LightingGesture::default().marquee().is_none());
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LightingGesture(SelectionGesture);

impl LightingGesture {
    /// O botão desceu em `at` (`point` no mundo). Devolve o gesto e, quando
    /// muda, a seleção nova.
    #[must_use]
    pub fn press(
        layer: LightingLayerSelection<'_>,
        camera: Camera,
        (at, point): (ScreenPoint, WorldPoint),
        shift: bool,
    ) -> (Self, Option<LightingPick>) {
        let handle = layer.handle_under(camera, at);
        if let Some((handle, start_bounds)) = handle.zip(layer.area_bounds()) {
            let resizing = SelectionGesture::Resizing {
                handle,
                start_bounds,
                bounds: start_bounds,
            };
            return (Self(resizing), None);
        }
        let Some(hit) = layer.hit_at(camera, at) else {
            let cleared = (!shift && !layer.selected.is_empty()).then(LightingPick::default);
            let boxing = SelectionGesture::BoxSelecting {
                start: point,
                end: point,
                additive: shift,
            };
            return (Self(boxing), cleared);
        };
        let next = layer.selected.clicked(hit, shift);
        if shift && layer.selected.contains(hit) {
            return (Self::default(), next);
        }
        let moving = SelectionGesture::Moving {
            start: point,
            delta: (0.0, 0.0),
        };
        (Self(moving), next)
    }

    /// Se há botão apertado num gesto.
    #[must_use]
    pub fn is_idle(self) -> bool {
        self.0 == SelectionGesture::Idle
    }

    /// O cursor foi a `point`; `snap` é o snap efetivo e `shift` mantém a
    /// proporção nas alças de canto.
    ///
    /// # Errors
    ///
    /// [`WorldError`] quando o ponto sai do mundo; o gesto fica como estava.
    pub fn drag(&mut self, point: WorldPoint, snap: bool, shift: bool) -> Result<(), WorldError> {
        self.0.drag(point, snap, shift)
    }

    /// A caixa de seleção em arraste.
    #[must_use]
    pub fn marquee(self) -> Option<WorldRect> {
        self.0.marquee()
    }

    /// O cursor que o gesto impõe enquanto dura.
    #[must_use]
    pub const fn cursor(self) -> Option<SelectionCursor> {
        self.0.cursor()
    }

    /// As selecionadas como ficariam agora; sem mudança (ou fora do mundo),
    /// `None`.
    #[must_use]
    pub fn preview(self, layer: LightingLayerSelection<'_>) -> Option<LightingChange> {
        let changed = match self.0 {
            SelectionGesture::Moving { delta, .. } if delta != (0.0, 0.0) => moved(layer, delta),
            SelectionGesture::Resizing {
                start_bounds,
                bounds,
                ..
            } if bounds != start_bounds => fitted(layer, (start_bounds, bounds)),
            _ => return None,
        };
        changed
            .inspect_err(|error| tracing::warn!(%error, "lighting gesture outside the world"))
            .ok()
    }

    /// O botão subiu: a seleção da caixa ou o comando do gesto; sem mudança,
    /// `None` (nenhum passo de undo).
    #[must_use]
    pub fn release(
        self,
        layer_id: LayerId,
        layer: LightingLayerSelection<'_>,
    ) -> Option<LightingRelease> {
        if let SelectionGesture::BoxSelecting {
            start,
            end,
            additive,
        } = self.0
        {
            let region = WorldRect::from_corners(start, end);
            return (start != end).then(|| LightingRelease::Select(layer.boxed(region, additive)));
        }
        let command = self.preview(layer)?.command(layer_id)?;
        Some(LightingRelease::Command(command))
    }
}

fn moved(
    layer: LightingLayerSelection<'_>,
    (dx, dy): (f32, f32),
) -> Result<LightingChange, OutOfWorld> {
    let lights = layer.chosen_lights().map(|light| {
        let position = light.position.offset(dx, dy)?;
        Ok(PointLight { position, ..*light })
    });
    let areas = layer.chosen_areas().map(|area| {
        let geometry = area.geometry.translated(dx, dy)?;
        Ok(reshaped(area, geometry))
    });
    Ok(LightingChange {
        lights: lights.collect::<Result<_, OutOfWorld>>()?,
        areas: areas.collect::<Result<_, OutOfWorld>>()?,
    })
}

fn fitted(
    layer: LightingLayerSelection<'_>,
    (from, to): (WorldRect, WorldRect),
) -> Result<LightingChange, OutOfWorld> {
    let areas = layer.chosen_areas().map(|area| {
        let geometry = area.geometry.fitted(from, to)?;
        Ok(reshaped(area, geometry))
    });
    Ok(LightingChange {
        lights: Vec::new(),
        areas: areas.collect::<Result<_, OutOfWorld>>()?,
    })
}

fn reshaped(area: &LightArea, geometry: ShapeGeometry) -> LightArea {
    LightArea {
        geometry,
        ..area.clone()
    }
}
