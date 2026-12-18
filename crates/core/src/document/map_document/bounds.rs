//! A caixa do que o mapa tem, para "Enquadrar tudo".

use super::super::{AreaFill, Layer, PlacedObject, Wall};
use crate::geometry::{WorldPoint, WorldRect};

pub(super) fn of_visible_layers(layers: &[Layer]) -> Option<WorldRect> {
    let visible = layers.iter().filter(|layer| layer.visible());
    visible
        .flat_map(|layer| {
            let shapes = layer.shapes().iter().map(AreaFill::bounds);
            let walls = layer.walls().iter().filter_map(wall_bounds);
            let objects = layer.objects().iter().map(PlacedObject::bounds);
            let notes = layer.notes().iter().map(|note| point(note.position));
            shapes
                .chain(walls)
                .chain(objects)
                .chain(lighting_bounds(layer))
                .chain(notes)
        })
        .reduce(WorldRect::union)
}

fn point(at: WorldPoint) -> WorldRect {
    WorldRect::from_corners(at, at)
}

/// A posição de cada luz (sem o raio) e a caixa de cada área.
fn lighting_bounds(layer: &Layer) -> impl Iterator<Item = WorldRect> {
    let lights = layer.lights().iter().map(|light| point(light.position));
    lights.chain(layer.areas().iter().map(|area| area.geometry.bounds()))
}

fn wall_bounds(wall: &Wall) -> Option<WorldRect> {
    let first = *wall.points().first()?;
    wall.points()
        .iter()
        .map(|point| WorldRect::from_corners(first, *point))
        .reduce(WorldRect::union)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_layer_has_no_bounds() {
        assert_eq!(of_visible_layers(&[]), None);
    }
}
