//! A lista `lights` do arquivo: os pontos de luz e os objetos acesos.

use serde::Serialize;

use super::clip::{Frame, hundredths};
use crate::document::{AreaEffect, ExportArea, Layer, LayerId, LightSource, MapDocument};
use crate::geometry::WorldPoint;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub(super) struct LightItem {
    pub(super) x: f64,
    pub(super) y: f64,
    pub(super) bright: f64,
    pub(super) dim: f64,
    pub(super) color: String,
}

/// As luzes das camadas escolhidas que caem na área. A camada de Iluminação com
/// opacidade 0 não acende; a opacidade da de Objetos não conta, como na cena.
pub(super) fn light_items(map: &MapDocument, chosen: &[LayerId], frame: Frame) -> Vec<LightItem> {
    let layers = map.layers().iter();
    layers
        .filter(|layer| chosen.contains(&layer.id()))
        .flat_map(sources)
        .filter(|&(position, _)| frame.contains(frame.local(position)))
        .map(|(position, source)| light_item(frame, position, source))
        .collect()
}

fn sources(layer: &Layer) -> impl Iterator<Item = (WorldPoint, LightSource)> + '_ {
    let shining = layer.opacity().get() > 0.0;
    let points = layer.lights().iter().filter(move |_| shining);
    let points = points.map(|light| (light.position, light.source));
    let objects = layer.objects().iter();
    let lit = objects.filter_map(|object| Some((object.position, object.light?)));
    points.chain(lit)
}

fn light_item(frame: Frame, position: WorldPoint, source: LightSource) -> LightItem {
    let [x, y] = frame.local(position);
    let radius = f64::from(source.radius.get());
    let softness = f64::from(source.softness.get());
    LightItem {
        x: hundredths(x),
        y: hundredths(y),
        bright: hundredths(radius * (1.0 - softness)),
        dim: hundredths(radius * softness),
        color: source.color.to_hex(),
    }
}

/// As áreas de iluminação que tocam a área exportada e não vão no arquivo.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct LeftOut {
    pub(super) light_areas: usize,
    pub(super) magic_darkness: usize,
}

pub(super) fn areas_left_out(map: &MapDocument, chosen: &[LayerId], area: ExportArea) -> LeftOut {
    let layers = map.layers().iter();
    let areas = layers
        .filter(|layer| chosen.contains(&layer.id()) && layer.opacity().get() > 0.0)
        .flat_map(Layer::areas)
        .filter(|found| found.geometry.bounds().intersects(area.bounds()));
    areas.fold(LeftOut::default(), |mut left_out, found| {
        match found.effect {
            AreaEffect::MagicDarkness => left_out.magic_darkness += 1,
            AreaEffect::Ambient(_) | AreaEffect::Light(_) => left_out.light_areas += 1,
        }
        left_out
    })
}
