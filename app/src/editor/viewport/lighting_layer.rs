//! A luz no viewport: um `g.lighting` que multiplica o mapa, composto como
//! manda a [`LightScene`] do core (base, áreas, luzes e áreas acesas em *screen*, escuridão
//! mágica). A cena sai do documento e é guardada entre os redesenhos; só a
//! conta mundo → tela (da [`Camera`]) refaz no pan e no zoom.

use std::cell::RefCell;
use std::rc::Rc;

use daidalos_core::document::MapDocument;
use daidalos_core::geometry::{ShapeGeometry, WorldRect};
use daidalos_core::lighting::{LightScene, SceneLight, light_scene};
use dioxus::prelude::*;

mod glow;

use glow::{GlowShape, GlowSvg, seen_glows};

use super::shape_layer::{ScreenShape, polygon_points, screen_shape, visible_world};
use crate::editor::camera::{Camera, CameraError, ViewportSize};

/// O teto de escuro no editor: com o mapa no breu ainda dá para editar.
const EDITOR_DARKNESS_OPACITY: &str = "0.85";

/// A cena do último documento visto. Calcular a visibilidade custa caro e não
/// depende da câmera.
#[derive(Debug, Clone, Default)]
pub(super) struct LightSceneCache {
    last: Rc<RefCell<Option<CachedScene>>>,
}

#[derive(Debug)]
struct CachedScene {
    document: Rc<MapDocument>,
    scene: Option<Rc<LightScene>>,
}

impl LightSceneCache {
    /// A cena de `document`; `None` com a iluminação desligada. A tela entrega
    /// uma cópia nova do documento a cada redesenho, então a comparação é pelo
    /// valor.
    pub(super) fn scene_of(&self, document: &Rc<MapDocument>) -> Option<Rc<LightScene>> {
        let mut last = self.last.borrow_mut();
        if let Some(cached) = last.as_ref().filter(|cached| cached.document == *document) {
            return cached.scene.clone();
        }
        let scene = light_scene(document).map(Rc::new);
        *last = Some(CachedScene {
            document: Rc::clone(document),
            scene: scene.clone(),
        });
        scene
    }
}

/// A cena já na tela, só com o que toca a vista.
#[derive(Debug, Clone, PartialEq)]
struct LightingSvg {
    base: String,
    areas: Vec<FilledOutline>,
    lights: Vec<LightSvg>,
    glows: Vec<GlowSvg>,
    darkness: Vec<FilledOutline>,
}

#[derive(Debug, Clone, PartialEq)]
struct FilledOutline {
    outline: ScreenShape,
    fill: String,
    opacity: f32,
}

/// Uma luz: o gradiente (centro e raio em pixels) e o polígono que ela alcança.
#[derive(Debug, Clone, PartialEq)]
struct LightSvg {
    gradient: String,
    cx: f32,
    cy: f32,
    radius: f32,
    color: String,
    strength: f32,
    /// Fração do raio até onde a força é cheia.
    full_until: f32,
    points: String,
}

fn lighting_svg(
    camera: Camera,
    size: ViewportSize,
    scene: &LightScene,
) -> Result<LightingSvg, CameraError> {
    let view = visible_world(camera, size)?;
    let seen = |geometry: &ShapeGeometry| geometry.bounds().intersects(view);
    let areas = scene.areas.iter().filter(|area| seen(&area.geometry));
    let areas = areas.map(|area| {
        let fill = area.color.to_hex();
        filled_outline(camera, &area.geometry, fill, area.strength.get())
    });
    let darkness = scene.darkness.iter().filter(|dark| seen(&dark.geometry));
    let darkness = darkness.map(|dark| {
        let fill = "#000000".to_owned();
        filled_outline(camera, &dark.geometry, fill, dark.strength.get())
    });
    Ok(LightingSvg {
        base: scene.base.to_hex(),
        areas: areas.collect::<Result<_, _>>()?,
        lights: seen_lights(camera, view, &scene.lights)?,
        glows: seen_glows(camera, view, &scene.glows)?,
        darkness: darkness.collect::<Result<_, _>>()?,
    })
}

fn filled_outline(
    camera: Camera,
    geometry: &ShapeGeometry,
    fill: String,
    opacity: f32,
) -> Result<FilledOutline, CameraError> {
    Ok(FilledOutline {
        outline: screen_shape(camera, geometry.view())?,
        fill,
        opacity,
    })
}

fn seen_lights(
    camera: Camera,
    view: WorldRect,
    lights: &[SceneLight],
) -> Result<Vec<LightSvg>, CameraError> {
    let mut seen = Vec::new();
    for light in lights {
        if !reach(light)?.intersects(view) {
            continue;
        }
        let gradient = format!("lighting-light-{}", seen.len());
        seen.push(light_svg(camera, light, gradient)?);
    }
    Ok(seen)
}

/// A caixa do mundo que a luz pode tocar.
fn reach(light: &SceneLight) -> Result<WorldRect, CameraError> {
    let radius = light.radius.get();
    let min = light.position.offset(-radius, -radius)?;
    let max = light.position.offset(radius, radius)?;
    Ok(WorldRect::from_corners(min, max))
}

fn light_svg(
    camera: Camera,
    light: &SceneLight,
    gradient: String,
) -> Result<LightSvg, CameraError> {
    let center = camera.world_to_screen(light.position)?;
    // `polygon_points` só devolve polígono; outra forma sairia sem área.
    let points = match polygon_points(camera, &light.polygon)? {
        ScreenShape::Polygon { points } => points,
        ScreenShape::Rect { .. } | ScreenShape::Ellipse { .. } => String::new(),
    };
    Ok(LightSvg {
        gradient,
        cx: center.x(),
        cy: center.y(),
        radius: light.radius.get() * camera.zoom().get(),
        color: light.color.to_hex(),
        strength: light.strength.get(),
        full_until: 1.0 - light.softness.get(),
        points,
    })
}

/// O mapa de luz de `document` por cima das camadas; nada com a iluminação
/// desligada. Erro da câmera não desenha a luz.
#[component]
pub(super) fn LightingLayer(
    camera: Camera,
    size: ViewportSize,
    document: Rc<MapDocument>,
) -> Element {
    let cache = use_hook(LightSceneCache::default);
    let Some(scene) = cache.scene_of(&document) else {
        return rsx! {};
    };
    match lighting_svg(camera, size, &scene) {
        Ok(drawn) => rsx! {
            LightingGroup { drawn }
        },
        Err(error) => {
            tracing::warn!(%error, "lighting outside the representable world");
            rsx! {}
        }
    }
}

/// O grupo na ordem de composição: base, áreas, luzes e escuridão.
#[component]
fn LightingGroup(drawn: LightingSvg) -> Element {
    rsx! {
        g {
            class: "lighting",
            style: "mix-blend-mode:multiply;isolation:isolate",
            opacity: EDITOR_DARKNESS_OPACITY,
            rect { class: "lighting-base", width: "100%", height: "100%", fill: drawn.base }
            for (index, area) in drawn.areas.into_iter().enumerate() {
                FilledShape { key: "{index}", class: "lighting-area", shape: area }
            }
            LightSpots { lights: drawn.lights }
            for (index, glow) in drawn.glows.into_iter().enumerate() {
                GlowShape { key: "{index}", glow }
            }
            for (index, dark) in drawn.darkness.into_iter().enumerate() {
                FilledShape { key: "{index}", class: "lighting-darkness", shape: dark }
            }
        }
    }
}

/// Os gradientes no `<defs>` e, para cada luz, o polígono somado em *screen*.
#[component]
fn LightSpots(lights: Vec<LightSvg>) -> Element {
    if lights.is_empty() {
        return rsx! {};
    }
    rsx! {
        defs {
            for light in lights.iter() {
                LightGradient { key: "{light.gradient}", light: light.clone() }
            }
        }
        for light in lights {
            polygon {
                key: "{light.gradient}",
                class: "lighting-light",
                points: light.points,
                fill: "url(#{light.gradient})",
                style: "mix-blend-mode:screen",
            }
        }
    }
}

/// Força cheia até `full_until`, caindo linear até zero no raio.
#[component]
fn LightGradient(light: LightSvg) -> Element {
    let LightSvg {
        gradient,
        cx,
        cy,
        radius,
        color,
        strength,
        full_until,
        ..
    } = light;
    rsx! {
        radialGradient {
            id: gradient,
            "gradientUnits": "userSpaceOnUse",
            cx: "{cx}",
            cy: "{cy}",
            r: "{radius}",
            stop { offset: "0", "stop-color": "{color}", "stop-opacity": "{strength}" }
            stop { offset: "{full_until}", "stop-color": "{color}", "stop-opacity": "{strength}" }
            stop { offset: "1", "stop-color": "{color}", "stop-opacity": "0" }
        }
    }
}

/// Uma área de ambiente ou de escuridão: o contorno preenchido.
#[component]
fn FilledShape(class: &'static str, shape: FilledOutline) -> Element {
    let FilledOutline {
        outline,
        fill,
        opacity,
    } = shape;
    match outline {
        ScreenShape::Rect {
            x,
            y,
            width,
            height,
        } => rsx! {
            rect { class, x: "{x}", y: "{y}", width: "{width}", height: "{height}", fill, "fill-opacity": "{opacity}" }
        },
        ScreenShape::Ellipse { cx, cy, rx, ry } => rsx! {
            ellipse { class, cx: "{cx}", cy: "{cy}", rx: "{rx}", ry: "{ry}", fill, "fill-opacity": "{opacity}" }
        },
        ScreenShape::Polygon { points } => rsx! {
            polygon { class, points, "fill-rule": "evenodd", fill, "fill-opacity": "{opacity}" }
        },
    }
}

#[cfg(test)]
mod tests;
