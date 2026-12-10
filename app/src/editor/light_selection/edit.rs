//! A barra e o teclado sobre a seleção da Iluminação: mudar um valor, duplicar
//! e apagar. Cada ação é um passo de undo.

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{
    AreaEffect, Color, Darkness, LayerId, LightArea, LightIntensity, LightRadius, LightSoftness,
    LightSource, PointLight,
};
use dioxus::prelude::{Key, Modifiers};

use super::{LightingChange, LightingLayerSelection, LightingPick, one_step, reshaped};
use crate::editor::area_drawing::{AreaEffectKind, AreaTint};
use crate::services::IdSource;

/// O deslocamento das cópias do Ctrl+D, em células, nos dois eixos.
const COPY_OFFSET: f32 = 0.5;

/// Um valor da luz escolhido na barra: só ele muda nas selecionadas.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::light_selection::LightEdit;
/// use daidalos_core::document::{Color, LightSource};
///
/// let red = LightEdit::Color(Color::rgb(0xff, 0, 0));
/// assert_eq!(red.apply(LightSource::DEFAULT).radius, LightSource::DEFAULT.radius);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LightEdit {
    /// O raio.
    Radius(LightRadius),
    /// A suavidade.
    Softness(LightSoftness),
    /// A intensidade.
    Intensity(LightIntensity),
    /// A cor.
    Color(Color),
}

impl LightEdit {
    /// `source` com o valor novo.
    #[must_use]
    pub const fn apply(self, source: LightSource) -> LightSource {
        match self {
            Self::Radius(radius) => LightSource { radius, ..source },
            Self::Softness(softness) => LightSource { softness, ..source },
            Self::Intensity(intensity) => LightSource {
                intensity,
                ..source
            },
            Self::Color(color) => LightSource { color, ..source },
        }
    }
}

/// Um valor da área escolhido na barra.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::light_selection::AreaEdit;
/// use daidalos_core::document::{AreaEffect, Color};
///
/// let red = AreaEdit::Color(Color::rgb(0xff, 0, 0));
/// assert_eq!(red.apply(AreaEffect::MagicDarkness), AreaEffect::MagicDarkness);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AreaEdit {
    /// Ambiente ou escuridão mágica.
    Kind(AreaEffectKind),
    /// A escuridão do "Ambiente".
    Darkness(Darkness),
    /// A cor do "Ambiente".
    Color(Color),
    /// Um valor da luz do efeito "Luz".
    Light(LightEdit),
}

impl AreaEdit {
    /// `tint` com o valor novo.
    #[must_use]
    pub const fn tinted(self, mut tint: AreaTint) -> AreaTint {
        match self {
            Self::Kind(kind) => tint.kind = kind,
            Self::Darkness(darkness) => tint.ambient.darkness = darkness,
            Self::Color(color) => tint.ambient.color = color,
            Self::Light(edit) => tint.glow = edit.apply(tint.glow),
        }
        tint
    }

    /// O efeito novo; escuridão e cor não mexem na escuridão mágica.
    #[must_use]
    pub fn apply(self, effect: AreaEffect) -> AreaEffect {
        self.tinted(AreaTint::from(effect)).effect()
    }
}

/// O que difere entre as luzes selecionadas (a barra mostra "—").
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::light_selection::LightMix;
///
/// assert_eq!(LightMix::of(&[]), LightMix::default());
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[expect(clippy::struct_excessive_bools, reason = "um por controle da barra")]
pub struct LightMix {
    /// Raios diferentes.
    pub radius: bool,
    /// Suavidades diferentes.
    pub softness: bool,
    /// Intensidades diferentes.
    pub intensity: bool,
    /// Cores diferentes.
    pub color: bool,
}

impl LightMix {
    /// Compara todas com a primeira.
    #[must_use]
    pub fn of(lights: &[PointLight]) -> Self {
        Self::of_sources(lights.iter().map(|light| light.source))
    }

    /// O mesmo sobre as fontes, sem o ponto (a luz dos objetos).
    pub(crate) fn of_sources(mut sources: impl Iterator<Item = LightSource>) -> Self {
        let Some(first) = sources.next() else {
            return Self::default();
        };
        sources.fold(Self::default(), |mix, source| Self {
            radius: mix.radius || source.radius != first.radius,
            softness: mix.softness || source.softness != first.softness,
            intensity: mix.intensity || source.intensity != first.intensity,
            color: mix.color || source.color != first.color,
        })
    }
}

/// O que difere entre as áreas selecionadas.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::light_selection::AreaMix;
///
/// assert_eq!(AreaMix::of(&[]), AreaMix::default());
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AreaMix {
    /// Há efeitos diferentes juntos.
    pub kind: bool,
    /// Escuridões diferentes.
    pub darkness: bool,
    /// Cores diferentes.
    pub color: bool,
    /// O que difere na luz das áreas com o efeito "Luz".
    pub light: LightMix,
}

impl AreaMix {
    /// Compara todas com a primeira.
    #[must_use]
    pub fn of(areas: &[LightArea]) -> Self {
        let sources = areas.iter().map(|area| AreaTint::from(area.effect).glow);
        let light = LightMix::of_sources(sources);
        let mut tints = areas.iter().map(|area| AreaTint::from(area.effect));
        let Some(first) = tints.next() else {
            return Self::default();
        };
        let mix = tints.fold(Self::default(), |mix, tint| Self {
            kind: mix.kind || tint.kind != first.kind,
            darkness: mix.darkness || tint.ambient.darkness != first.ambient.darkness,
            color: mix.color || tint.ambient.color != first.ambient.color,
            light: LightMix::default(),
        });
        Self { light, ..mix }
    }
}

/// O comando que leva `edit` às luzes selecionadas; nenhuma muda → `None`.
#[must_use]
pub fn restyled_lights(
    layer_id: LayerId,
    layer: LightingLayerSelection<'_>,
    edit: LightEdit,
) -> Option<EditCommand> {
    let changed = layer.chosen_lights().filter_map(|light| {
        let source = edit.apply(light.source);
        (source != light.source).then_some(PointLight { source, ..*light })
    });
    let change = LightingChange {
        lights: changed.collect(),
        areas: Vec::new(),
    };
    change.command(layer_id)
}

/// O comando que leva `edit` às áreas selecionadas; nenhuma muda → `None`.
#[must_use]
pub fn restyled_areas(
    layer_id: LayerId,
    layer: LightingLayerSelection<'_>,
    edit: AreaEdit,
) -> Option<EditCommand> {
    let changed = layer.chosen_areas().filter_map(|area| {
        let effect = edit.apply(area.effect);
        (effect != area.effect).then(|| LightArea {
            effect,
            ..area.clone()
        })
    });
    let change = LightingChange {
        lights: Vec::new(),
        areas: changed.collect(),
    };
    change.command(layer_id)
}

/// Uma ação sobre a seleção (barra e teclado).
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::light_selection::LightingAction;
/// use dioxus::prelude::{Key, Modifiers};
///
/// let ctrl_d = Key::Character("d".to_owned());
/// let action = LightingAction::from_key(&ctrl_d, Modifiers::CONTROL);
/// assert_eq!(action, Some(LightingAction::Duplicate));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LightingAction {
    /// Copia a (+0,5; +0,5) e seleciona as cópias.
    Duplicate,
    /// Apaga.
    Delete,
}

impl LightingAction {
    /// Ctrl+D duplica; Del segue o caminho da seleção.
    #[must_use]
    pub fn from_key(key: &Key, modifiers: Modifiers) -> Option<Self> {
        let Key::Character(text) = key else {
            return None;
        };
        let command = modifiers.intersects(Modifiers::CONTROL | Modifiers::META);
        let duplicate = command && !modifiers.contains(Modifiers::ALT);
        (duplicate && text.eq_ignore_ascii_case("d")).then_some(Self::Duplicate)
    }

    /// O comando e a seleção que fica; sem seleção (ou duplicar sem `ids`),
    /// `None`.
    #[must_use]
    pub fn edit(
        self,
        layer_id: LayerId,
        layer: LightingLayerSelection<'_>,
        ids: Option<&dyn IdSource>,
    ) -> Option<(EditCommand, LightingPick)> {
        match self {
            Self::Duplicate => duplicated(layer_id, layer, ids?),
            Self::Delete => {
                removed(layer_id, layer).map(|command| (command, LightingPick::default()))
            }
        }
    }
}

fn removed(layer: LayerId, selection: LightingLayerSelection<'_>) -> Option<EditCommand> {
    let lights: Vec<_> = selection.chosen_lights().map(|light| light.id).collect();
    let areas: Vec<_> = selection.chosen_areas().map(|area| area.id).collect();
    let lights = (!lights.is_empty()).then_some(EditCommand::RemoveLights { layer, ids: lights });
    let areas = (!areas.is_empty()).then_some(EditCommand::RemoveAreas { layer, ids: areas });
    one_step(lights.into_iter().chain(areas).collect())
}

fn duplicated(
    layer: LayerId,
    selection: LightingLayerSelection<'_>,
    ids: &dyn IdSource,
) -> Option<(EditCommand, LightingPick)> {
    let lights: Vec<PointLight> = selection
        .chosen_lights()
        .filter_map(|light| {
            let position = light.position.offset(COPY_OFFSET, COPY_OFFSET);
            let position = position.inspect_err(|error| tracing::warn!(%error, "copy refused"));
            Some(PointLight {
                id: ids.light_id(),
                position: position.ok()?,
                source: light.source,
            })
        })
        .collect();
    let areas: Vec<LightArea> = selection
        .chosen_areas()
        .filter_map(|area| {
            let geometry = area.geometry.translated(COPY_OFFSET, COPY_OFFSET);
            let geometry = geometry.inspect_err(|error| tracing::warn!(%error, "copy refused"));
            Some(LightArea {
                id: ids.area_id(),
                ..reshaped(area, geometry.ok()?)
            })
        })
        .collect();
    let pick = LightingPick {
        lights: lights.iter().map(|light| light.id).collect(),
        areas: areas.iter().map(|area| area.id).collect(),
    };
    let lights = (!lights.is_empty()).then_some(EditCommand::AddLights { layer, lights });
    let areas = (!areas.is_empty()).then_some(EditCommand::AddAreas { layer, areas });
    let command = one_step(lights.into_iter().chain(areas).collect())?;
    Some((command, pick))
}
