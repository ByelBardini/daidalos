//! As paredes de uma camada: os trechos sem os vãos (`wall_pieces`) traçados com
//! junta em miter, e por cima de cada uma as portas e janelas dela.

use tiny_skia::{Path, PathBuilder};

use super::Surface;
use super::assets::AssetCache;
use super::canvas::Projection;
use super::openings;
use super::paint::Ink;
use super::path::{outline_of, polyline};
use crate::document::Wall;
use crate::geometry::{WorldPoint, wall_pieces};

/// Espessura mínima da parede: a mesma da tela.
const MIN_WALL_PX: f32 = 0.5;

pub(super) fn draw(surface: &mut Surface<'_>, walls: &[Wall], assets: &mut AssetCache<'_>) {
    for wall in walls {
        let ink = Ink::of(wall.paint(), assets, surface.projection);
        if let Some(body) = body_of(wall, surface.projection) {
            surface.fill(&body, &ink);
        }
        openings::draw(surface, wall, assets);
    }
}

/// A espessura da parede em pixels.
pub(super) fn thickness_of(wall: &Wall, projection: Projection) -> f32 {
    (wall.thickness().get() * projection.zoom()).max(MIN_WALL_PX)
}

/// Todos os trechos num caminho só, já com a espessura.
fn body_of(wall: &Wall, projection: Projection) -> Option<Path> {
    let mut path = PathBuilder::new();
    for piece in wall_pieces(wall) {
        trace(&mut path, &piece, wall.is_closed(), projection);
    }
    outline_of(&path.finish()?, thickness_of(wall, projection))
}

/// A parede fechada sem vãos volta ao primeiro ponto: fechar o caminho dá a
/// junta também nesse canto.
fn trace(path: &mut PathBuilder, piece: &[WorldPoint], closed: bool, projection: Projection) {
    match piece.split_last() {
        Some((last, ring)) if closed && ring.first() == Some(last) => {
            polyline(path, ring, projection);
            path.close();
        }
        _ => polyline(path, piece, projection),
    }
}

#[cfg(test)]
mod tests {
    use crate::document::{
        Color, LayerId, MAP_BACKGROUND_DEFAULT, Paint, Rotation, TextureOffset, TextureScale, Wall,
        WallId, WallThickness,
    };
    use crate::render::tests::{RED, Scene, checker, opaque, pixel, point};

    fn wall(points: &[(f32, f32)], closed: bool, paint: Paint) -> Wall {
        let id = WallId::from_uuid(uuid::Uuid::from_u128(7));
        let points = points.iter().map(|&(x, y)| point(x, y)).collect();
        let thickness = WallThickness::new(0.5).unwrap();
        Wall::new(id, points, closed, thickness, paint, Vec::new()).unwrap()
    }

    fn scene_with(walls: Vec<Wall>) -> Scene {
        let mut scene = Scene::of(vec![]);
        let layer = scene.map.layer_mut(LayerId::SECOND).unwrap();
        layer.walls_mut().unwrap().extend(walls);
        scene.layers = vec![LayerId::SECOND];
        scene
    }

    #[test]
    fn straight_wall_is_as_thick_as_asked_and_ends_flat() {
        let line = wall(&[(1.0, 2.5), (4.0, 2.5)], false, Paint::Solid(RED));
        let tile = scene_with(vec![line]).whole();
        assert_eq!(pixel(&tile, 50, 45), opaque(RED));
        assert_eq!(pixel(&tile, 50, 54), opaque(RED));
        for (x, y) in [(50, 43), (50, 56), (18, 50), (81, 50)] {
            let found = pixel(&tile, x, y);
            assert_eq!(found, opaque(MAP_BACKGROUND_DEFAULT), "({x}, {y})");
        }
    }

    #[test]
    fn corner_of_a_wall_is_a_full_miter() {
        let bend = [(0.5, 0.5), (2.5, 0.5), (2.5, 2.5)];
        let tile = scene_with(vec![wall(&bend, false, Paint::Solid(RED))]).whole();
        assert_eq!(pixel(&tile, 53, 6), opaque(RED));
    }

    #[test]
    fn closed_wall_also_has_a_miter_where_it_closes() {
        let square = [(1.0, 1.0), (4.0, 1.0), (4.0, 4.0), (1.0, 4.0)];
        let tile = scene_with(vec![wall(&square, true, Paint::Solid(RED))]).whole();
        assert_eq!(pixel(&tile, 16, 16), opaque(RED));
        assert_eq!(pixel(&tile, 50, 50), opaque(MAP_BACKGROUND_DEFAULT));
    }

    #[test]
    fn textured_wall_shows_the_texture() {
        let (texture, bytes) = checker();
        let paint = Paint::Texture {
            texture: texture.clone(),
            scale: TextureScale::new(2.0).unwrap(),
            fallback: Color::rgb(1, 2, 3),
            rotation: Rotation::default(),
            offset: TextureOffset::default(),
        };
        let mut scene = scene_with(vec![wall(&[(0.0, 0.5), (5.0, 0.5)], false, paint)]);
        scene.assets.textures.insert(texture, bytes);
        let tile = scene.whole();
        let [first, _, second, _] = pixel(&tile, 10, 10);
        assert!(first > 150 && second < 50, "{first} {second}");
        let [third, _, fourth, _] = pixel(&tile, 30, 10);
        assert!(third < 50 && fourth > 150, "{third} {fourth}");
    }
}
