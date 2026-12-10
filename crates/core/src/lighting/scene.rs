use super::emitters::emitter_points;
use super::{LightBlockers, visibility_polygon};
use crate::document::{
    Ambient, AreaEffect, Color, Layer, LightRadius, LightSoftness, LightSource, MapDocument,
    Opacity,
};
use crate::geometry::{ShapeGeometry, WorldPoint};

/// Tudo o que se ilumina num mapa, na ordem de composição: a cor-base, as áreas
/// de ambiente por cima dela, as luzes somadas em *screen* e, por último, a
/// escuridão mágica. O resultado multiplica o mapa.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{DocumentName, MapDocument};
/// use daidalos_core::lighting::light_scene;
///
/// let map = MapDocument::new(DocumentName::new("Cripta")?);
/// assert_eq!(light_scene(&map), None);
/// # Ok::<(), daidalos_core::document::DocumentNameError>(())
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct LightScene {
    /// Multiplicador do mapa fora das áreas.
    pub base: Color,
    /// Áreas que trocam o ambiente, de baixo para cima.
    pub areas: Vec<SceneArea>,
    /// Pontos de luz e objetos acesos.
    pub lights: Vec<SceneLight>,
    /// Áreas de escuridão mágica.
    pub darkness: Vec<SceneDarkness>,
    /// Áreas que emitem luz: somam como as luzes, sem sombra.
    pub glows: Vec<SceneGlow>,
}

/// Uma área que troca o ambiente.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{Color, Opacity};
/// use daidalos_core::geometry::{ShapeGeometry, WorldPoint, WorldRect};
/// use daidalos_core::lighting::SceneArea;
///
/// let corners = (WorldPoint::new(0.0, 0.0)?, WorldPoint::new(2.0, 2.0)?);
/// let area = SceneArea {
///     geometry: ShapeGeometry::rect(WorldRect::from_corners(corners.0, corners.1))?,
///     color: Color::rgb(0, 0, 0),
///     strength: Opacity::new(0.5)?,
/// };
/// assert_eq!(area.strength.get(), 0.5);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct SceneArea {
    /// O contorno.
    pub geometry: ShapeGeometry,
    /// Multiplicador do mapa dentro dela, já com a escuridão aplicada.
    pub color: Color,
    /// Quanto a área cobre o que está embaixo (a opacidade da camada).
    pub strength: Opacity,
}

/// Uma área onde nada ilumina.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::Opacity;
/// use daidalos_core::geometry::{ShapeGeometry, WorldPoint, WorldRect};
/// use daidalos_core::lighting::SceneDarkness;
///
/// let corners = (WorldPoint::new(0.0, 0.0)?, WorldPoint::new(2.0, 2.0)?);
/// let dark = SceneDarkness {
///     geometry: ShapeGeometry::rect(WorldRect::from_corners(corners.0, corners.1))?,
///     strength: Opacity::new(1.0)?,
/// };
/// assert_eq!(dark.strength.get(), 1.0);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct SceneDarkness {
    /// O contorno.
    pub geometry: ShapeGeometry,
    /// Quanto escurece (a opacidade da camada).
    pub strength: Opacity,
}

/// Uma área que é fonte de luz. A força é cheia até `radius × (1 − softness)`
/// do contorno e cai até zero em `radius`; só aparece dentro de `reach`.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{LightSource, Opacity};
/// use daidalos_core::geometry::{ShapeGeometry, WorldPoint, WorldRect};
/// use daidalos_core::lighting::SceneGlow;
///
/// let corners = (WorldPoint::new(0.0, 0.0)?, WorldPoint::new(2.0, 2.0)?);
/// let glow = SceneGlow {
///     geometry: ShapeGeometry::rect(WorldRect::from_corners(corners.0, corners.1))?,
///     color: LightSource::DEFAULT.color,
///     radius: LightSource::DEFAULT.radius,
///     softness: LightSource::DEFAULT.softness,
///     strength: Opacity::new(0.9)?,
///     reach: Vec::new(),
/// };
/// assert_eq!(glow.radius.get(), 4.0);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct SceneGlow {
    /// O contorno que emite.
    pub geometry: ShapeGeometry,
    /// Cor.
    pub color: Color,
    /// Alcance a partir do contorno, em células.
    pub radius: LightRadius,
    /// Fração do alcance em que a força cai.
    pub softness: LightSoftness,
    /// A intensidade vezes a opacidade da camada de Iluminação.
    pub strength: Opacity,
    /// O que a luz alcança: a união dos polígonos de visibilidade dos pontos
    /// emissores da área (é o que faz a sombra).
    pub reach: Vec<Vec<WorldPoint>>,
}

/// Uma luz já recortada pelas sombras. A força é cheia até
/// `radius × (1 − softness)` e cai linear até zero em `radius`.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{LightSource, Opacity};
/// use daidalos_core::geometry::WorldPoint;
/// use daidalos_core::lighting::SceneLight;
///
/// let light = SceneLight {
///     position: WorldPoint::new(0.0, 0.0)?,
///     color: LightSource::DEFAULT.color,
///     radius: LightSource::DEFAULT.radius,
///     softness: LightSource::DEFAULT.softness,
///     strength: Opacity::new(0.9)?,
///     polygon: Vec::new(),
/// };
/// assert_eq!(light.radius.get(), 4.0);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct SceneLight {
    /// Centro da luz.
    pub position: WorldPoint,
    /// Cor.
    pub color: Color,
    /// Alcance, em células.
    pub radius: LightRadius,
    /// Fração do raio em que a força cai.
    pub softness: LightSoftness,
    /// Força no centro: a intensidade vezes a opacidade da camada de Iluminação.
    pub strength: Opacity,
    /// O que a luz alcança (ver [`visibility_polygon`]).
    pub polygon: Vec<WorldPoint>,
}

/// A cena de luz do documento; `None` com a iluminação desligada. Camada oculta
/// não contribui, nem a de Iluminação com opacidade zero.
///
/// # Examples
///
/// ```
/// use daidalos_core::document::{DocumentName, MapDocument};
/// use daidalos_core::lighting::light_scene;
///
/// let map = MapDocument::new(DocumentName::new("Cripta")?);
/// assert!(light_scene(&map).is_none());
/// # Ok::<(), daidalos_core::document::DocumentNameError>(())
/// ```
#[must_use]
pub fn light_scene(document: &MapDocument) -> Option<LightScene> {
    let settings = document.lighting();
    if !settings.enabled {
        return None;
    }
    let mut scene = LightScene {
        base: multiplier(settings.ambient),
        areas: Vec::new(),
        lights: Vec::new(),
        darkness: Vec::new(),
        glows: Vec::new(),
    };
    let blockers = LightBlockers::from_document(document);
    for layer in document.layers().iter().filter(|layer| layer.visible()) {
        scene.add_lighting_layer(layer, &blockers);
        scene.add_lit_objects(layer, &blockers);
    }
    Some(scene)
}

impl LightScene {
    fn add_lighting_layer(&mut self, layer: &Layer, blockers: &LightBlockers) {
        let strength = layer.opacity();
        if strength.get() <= 0.0 {
            return;
        }
        for light in layer.lights() {
            let lit = scene_light(light.position, light.source, strength, blockers);
            self.lights.push(lit);
        }
        for area in layer.areas() {
            let geometry = area.geometry.clone();
            match area.effect {
                AreaEffect::Light(source) => {
                    let glow = scene_glow(geometry, source, strength, blockers);
                    self.glows.push(glow);
                }
                effect => self.add_area(geometry, effect, strength),
            }
        }
    }

    /// Ambiente e escuridão mágica; a luz vira `SceneGlow` em quem chama.
    fn add_area(&mut self, geometry: ShapeGeometry, effect: AreaEffect, strength: Opacity) {
        match effect {
            AreaEffect::Ambient(ambient) => self.areas.push(SceneArea {
                geometry,
                color: multiplier(ambient),
                strength,
            }),
            AreaEffect::MagicDarkness => {
                self.darkness.push(SceneDarkness { geometry, strength });
            }
            AreaEffect::Light(_) => {}
        }
    }

    /// A opacidade da camada de Objetos não enfraquece a luz deles.
    fn add_lit_objects(&mut self, layer: &Layer, blockers: &LightBlockers) {
        let lit = layer.objects().iter().filter_map(|object| {
            let source = object.light?;
            let full = Opacity::new(1.0).ok()?;
            Some(scene_light(object.position, source, full, blockers))
        });
        self.lights.extend(lit);
    }
}

fn scene_light(
    position: WorldPoint,
    source: LightSource,
    layer: Opacity,
    blockers: &LightBlockers,
) -> SceneLight {
    SceneLight {
        position,
        color: source.color,
        radius: source.radius,
        softness: source.softness,
        strength: scaled(source.intensity.get(), layer),
        polygon: visibility_polygon(position, source.radius, blockers),
    }
}

fn scene_glow(
    geometry: ShapeGeometry,
    source: LightSource,
    layer: Opacity,
    blockers: &LightBlockers,
) -> SceneGlow {
    let reach = emitter_points(&geometry)
        .into_iter()
        .map(|point| visibility_polygon(point, source.radius, blockers))
        .collect();
    SceneGlow {
        geometry,
        color: source.color,
        radius: source.radius,
        softness: source.softness,
        strength: scaled(source.intensity.get(), layer),
        reach,
    }
}

#[expect(
    clippy::expect_used,
    reason = "o produto de dois valores de 0.0..=1.0 fica na faixa"
)]
fn scaled(intensity: f32, layer: Opacity) -> Opacity {
    Opacity::new(intensity * layer.get()).expect("a product of two fractions stays in 0.0..=1.0")
}

/// `branco × (1 − darkness) + color × darkness`, canal a canal.
fn multiplier(ambient: Ambient) -> Color {
    let darkness = ambient.darkness.get();
    let mix = |channel: u8| {
        let value = 255.0 * (1.0 - darkness) + f32::from(channel) * darkness;
        nearest_channel(value)
    };
    let color = ambient.color;
    Color::rgb(mix(color.red()), mix(color.green()), mix(color.blue()))
}

/// Arredonda sem `as`, que truncaria calado.
fn nearest_channel(value: f32) -> u8 {
    (0..u8::MAX)
        .find(|&step| value < f32::from(step) + 0.5)
        .unwrap_or(u8::MAX)
}

#[cfg(test)]
mod tests;
