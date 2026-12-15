//! A luz do arquivo: o mapa de luz da cena (base, áreas, luzes e áreas acesas
//! em *screen*, escuridão mágica) multiplica o mapa. É o `g.lighting` do
//! viewport, sem o teto de escuro do editor.

use std::rc::Rc;

use tiny_skia::{FillRule, Path, PathBuilder, Pixmap};

use super::canvas::{PixelRect, Projection, scaled, whole};
use super::mask::Coverage;
use super::path::{polyline, shape_path};
use super::{RenderView, Surface, glow, layer_filter, pixels_of};
use crate::document::{Color, MapDocument, Opacity};
use crate::geometry::ShapeGeometry;
use crate::lighting::{LightScene, SceneLight, light_scene};

/// A cena do último documento filtrado: a visibilidade custa caro e vale para
/// todos os ladrilhos de uma exportação.
#[derive(Default)]
pub(super) struct SceneCache {
    last: Option<(MapDocument, Rc<LightScene>)>,
}

impl SceneCache {
    /// `None` com a iluminação do mapa desligada.
    fn scene_of(&mut self, view: &RenderView<'_>) -> Option<Rc<LightScene>> {
        if !view.document.lighting().enabled {
            return None;
        }
        let lit = layer_filter::only_chosen(view.document, view.layers);
        if let Some((known, scene)) = &self.last
            && *known == lit
        {
            return Some(Rc::clone(scene));
        }
        let scene = Rc::new(light_scene(&lit)?);
        self.last = Some((lit, Rc::clone(&scene)));
        Some(scene)
    }
}

/// O mapa de luz de um ladrilho: por quanto cada pixel do mapa é multiplicado.
pub(super) struct LightMap {
    region: PixelRect,
    pixels: Vec<[u8; 3]>,
}

impl LightMap {
    fn new(region: PixelRect, base: Color) -> Self {
        Self {
            region,
            pixels: vec![channels(base); region.area()],
        }
    }

    pub(super) const fn region(&self) -> PixelRect {
        self.region
    }

    /// `color` por cima do que há, no caminho (ambiente e escuridão).
    fn cover(&mut self, path: &Path, color: Color, strength: Opacity) {
        let Some(rect) = pixels_of(path).intersect(self.region) else {
            return;
        };
        let coverage = Coverage::of(path, FillRule::EvenOdd, rect);
        let strength = byte(strength.get());
        let top = channels(color);
        for (x, y) in rect.pixels() {
            let alpha = scaled(coverage.at(x, y), strength);
            let pixel = &mut self.pixels[self.region.index_of(x, y)];
            *pixel = std::array::from_fn(|at| {
                scaled(top[at], alpha).saturating_add(scaled(pixel[at], 255 - alpha))
            });
        }
    }

    /// Soma `color` em *screen* nos pixels de `rect`, com o alfa que `alpha` dá.
    pub(super) fn screen(&mut self, rect: PixelRect, color: Color, alpha: impl Fn(i32, i32) -> u8) {
        let light = channels(color);
        for (x, y) in rect.pixels() {
            let alpha = alpha(x, y);
            let pixel = &mut self.pixels[self.region.index_of(x, y)];
            *pixel = std::array::from_fn(|at| {
                let added = scaled(scaled(light[at], alpha), 255 - pixel[at]);
                pixel[at].saturating_add(added)
            });
        }
    }

    fn multiply(&self, pixmap: &mut Pixmap) {
        let pixels = pixmap.data_mut().as_chunks_mut::<4>().0;
        for (pixel, light) in pixels.iter_mut().zip(&self.pixels) {
            for (channel, &factor) in pixel.iter_mut().zip(light) {
                *channel = scaled(*channel, factor);
            }
        }
    }
}

/// Escurece e ilumina o ladrilho de `surface`, já com as camadas.
pub(super) fn shade(view: &RenderView<'_>, cache: &mut SceneCache, surface: &mut Surface<'_>) {
    if let Some(scene) = cache.scene_of(view) {
        light_map(&scene, surface.projection, surface.region).multiply(surface.pixmap);
    }
}

/// A cena composta na ordem do viewport.
fn light_map(scene: &LightScene, projection: Projection, region: PixelRect) -> LightMap {
    let mut map = LightMap::new(region, scene.base);
    let path_of = |geometry: &ShapeGeometry| shape_path(geometry, projection);
    for area in &scene.areas {
        if let Some(path) = path_of(&area.geometry) {
            map.cover(&path, area.color, area.strength);
        }
    }
    for light in &scene.lights {
        spot(&mut map, light, projection);
    }
    for lit in &scene.glows {
        glow::paint(&mut map, lit, projection);
    }
    for dark in &scene.darkness {
        if let Some(path) = path_of(&dark.geometry) {
            map.cover(&path, Color::rgb(0, 0, 0), dark.strength);
        }
    }
    map
}

/// Uma luz: o gradiente radial recortado pelo que ela alcança.
fn spot(map: &mut LightMap, light: &SceneLight, projection: Projection) {
    let mut path = PathBuilder::new();
    polyline(&mut path, &light.polygon, projection);
    path.close();
    let Some(path) = path.finish() else {
        return;
    };
    let Some(rect) = pixels_of(&path).intersect(map.region()) else {
        return;
    };
    let reach = Coverage::of(&path, FillRule::Winding, rect);
    let fade = Fade::of(light, projection);
    map.screen(rect, light.color, |x, y| {
        scaled(reach.at(x, y), fade.at(x, y))
    });
}

/// A força de uma luz pela distância: cheia até `full_until` do raio e linear
/// até zero nele.
struct Fade {
    center: (f32, f32),
    radius: f32,
    full_until: f32,
    strength: f32,
}

impl Fade {
    fn of(light: &SceneLight, projection: Projection) -> Self {
        Self {
            center: projection.point(light.position),
            radius: light.radius.get() * projection.zoom(),
            full_until: 1.0 - light.softness.get(),
            strength: light.strength.get(),
        }
    }

    fn at(&self, x: i32, y: i32) -> u8 {
        let (dx, dy) = (middle(x) - self.center.0, middle(y) - self.center.1);
        let distance = dx.hypot(dy) / self.radius;
        if distance >= 1.0 {
            return 0;
        }
        let falling = (1.0 - distance) / (1.0 - self.full_until).max(f32::EPSILON);
        byte(self.strength * falling.min(1.0))
    }
}

/// O centro do pixel.
#[expect(
    clippy::as_conversions,
    clippy::cast_precision_loss,
    reason = "coordenada de pixel bem abaixo de 2^24: exata no f32"
)]
pub(super) fn middle(pixel: i32) -> f32 {
    pixel as f32 + 0.5
}

/// Fração de 0 a 1 → alfa de 0 a 255.
fn byte(fraction: f32) -> u8 {
    u8::try_from(whole((fraction * 255.0).round())).unwrap_or(0)
}

fn channels(color: Color) -> [u8; 3] {
    [color.red(), color.green(), color.blue()]
}

#[cfg(test)]
mod tests;
