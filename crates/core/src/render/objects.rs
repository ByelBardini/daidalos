//! Os objetos de uma camada: a imagem esticada na caixa girada do objeto, com
//! espelhamento, amostra bilinear e a tinta dele. A conta parte da posição do pixel na imagem,
//! então não muda com o ladrilho.

use tiny_skia::{Path, PathBuilder};

use super::Surface;
use super::assets::AssetCache;
use super::canvas::Projection;
use super::paint::{Mips, fixed, mixed, texel};
use crate::document::{PlacedObject, Tint};
use crate::texture::Bitmap;

pub(super) fn draw(
    surface: &mut Surface<'_>,
    objects: &[PlacedObject],
    assets: &mut AssetCache<'_>,
) {
    for object in objects {
        if let Some(image) = assets.image(&object.asset) {
            stamp(surface, object, &image);
        }
    }
}

/// Leva o centro de um pixel da imagem ao ponto da imagem do objeto.
struct Placement {
    center: (f64, f64),
    sin_cos: (f64, f64),
    /// Com sinal negativo no eixo espelhado.
    size: (f64, f64),
}

impl Placement {
    fn of(object: &PlacedObject, projection: Projection) -> Self {
        let (x, y) = projection.point(object.position);
        let pixels = f64::from(object.scale.get()) * f64::from(projection.zoom());
        let signed = |side: f32, flipped: bool| {
            let side = f64::from(side) * pixels;
            if flipped { -side } else { side }
        };
        Self {
            center: (f64::from(x), f64::from(y)),
            sin_cos: f64::from(object.rotation.degrees()).to_radians().sin_cos(),
            size: (
                signed(object.size.width(), object.flip_x),
                signed(object.size.height(), object.flip_y),
            ),
        }
    }

    /// Onde o pixel `(x, y)` cai na imagem do objeto, de 0 a 1 em cada eixo.
    fn unit(&self, x: i32, y: i32) -> (f64, f64) {
        let dx = f64::from(x) + 0.5 - self.center.0;
        let dy = f64::from(y) + 0.5 - self.center.1;
        let (sin, cos) = self.sin_cos;
        let across = (dx * cos + dy * sin) / self.size.0 + 0.5;
        let down = (dy * cos - dx * sin) / self.size.1 + 0.5;
        (across, down)
    }

    /// O maior lado desenhado, em pixels.
    fn longest_side(&self) -> f64 {
        self.size.0.abs().max(self.size.1.abs())
    }
}

fn stamp(surface: &mut Surface<'_>, object: &PlacedObject, image: &Mips) {
    let Some(outline) = outline_of_box(object, surface.projection) else {
        return;
    };
    let placement = Placement::of(object, surface.projection);
    let bitmap = image.level_for(placement.longest_side());
    surface.paint(&outline, |x, y| {
        tinted(sample(bitmap, placement.unit(x, y)), object.tint)
    });
}

/// A amostra com a tinta do objeto. A conta é linear, então vale com o alfa já
/// multiplicado, que fica como está.
fn tinted(sample: [u8; 4], tint: Option<Tint>) -> [u8; 4] {
    let Some(tint) = tint else {
        return sample;
    };
    let [red, green, blue, alpha] = sample;
    let [red, green, blue] = tint.apply([red, green, blue]);
    [red, green, blue, alpha]
}

fn outline_of_box(object: &PlacedObject, projection: Projection) -> Option<Path> {
    let [first, rest @ ..] = object.oriented_box().corners();
    let mut path = PathBuilder::new();
    let (x, y) = projection.point(first);
    path.move_to(x, y);
    for corner in rest {
        let (x, y) = projection.point(corner);
        path.line_to(x, y);
    }
    path.close();
    path.finish()
}

/// Amostra bilinear que repete o texel da borda.
pub(super) fn sample(bitmap: &Bitmap, (across, down): (f64, f64)) -> [u8; 4] {
    let (left, right, to_right) = clamped(across, bitmap.width);
    let (above, below, to_below) = clamped(down, bitmap.height);
    let row = |line: u32| {
        let from = texel(bitmap, left, line);
        mixed(from, texel(bitmap, right, line), to_right)
    };
    mixed(row(above), row(below), to_below)
}

/// Os dois texels em volta de `unit` e o peso do segundo, de 0 a 256.
fn clamped(unit: f64, texels: u32) -> (u32, u32, u16) {
    let last = texels.saturating_sub(1);
    let at = (unit * f64::from(texels) - 0.5).clamp(0.0, f64::from(last));
    let first = u32::from(fixed(at.floor())).min(last);
    let weight = fixed((at - at.floor()) * 256.0);
    (first, first.saturating_add(1).min(last), weight)
}

#[cfg(test)]
mod tests {
    use crate::document::{
        Color, LayerId, MAP_BACKGROUND_DEFAULT, ObjectAssetId, ObjectId, ObjectRef, ObjectScale,
        ObjectSize, Paint, PlacedObject, Rotation, Tint, TintStrength, Wall, WallId, WallThickness,
    };
    use crate::render::tests::{BLUE, RED, Scene, assert_same_pixels, opaque, pixel, point};
    use crate::render::{AssetCache, RenderReport, TileRect, render_report};
    use crate::texture::png_of;

    const GREEN: [u8; 4] = [0, 200, 0, 255];

    fn asset(name: &str) -> ObjectRef {
        ObjectRef::Builtin {
            id: ObjectAssetId::new(name).unwrap(),
        }
    }

    /// Objeto de `width × height` células centrado em (2,5; 2,5).
    fn object(width: f32, height: f32) -> PlacedObject {
        PlacedObject {
            id: ObjectId::from_uuid(uuid::Uuid::from_u128(5)),
            asset: asset("mesa"),
            position: point(2.5, 2.5),
            size: ObjectSize::new(width, height).unwrap(),
            rotation: Rotation::default(),
            scale: ObjectScale::DEFAULT,
            flip_x: false,
            flip_y: false,
            light: None,
            blocks_light: false,
            tint: None,
            group: None,
        }
    }

    /// A imagem "mesa" tem dois pixels, vermelho e azul, em `columns` colunas.
    fn scene_with(object: PlacedObject, columns: u32) -> Scene {
        let mut scene = Scene::of(vec![]);
        let bytes = png_of(columns, &[opaque(RED), opaque(BLUE)]);
        scene.assets.images.insert(asset("mesa"), bytes);
        let layer = scene.map.layer_mut(LayerId::THIRD).unwrap();
        layer.objects_mut().unwrap().push(object);
        scene.layers = vec![LayerId::THIRD];
        scene
    }

    fn background() -> [u8; 4] {
        opaque(MAP_BACKGROUND_DEFAULT)
    }

    #[test]
    fn image_is_stretched_over_the_box_of_the_object() {
        let tile = scene_with(object(2.0, 1.0), 2).whole();
        assert_eq!(pixel(&tile, 33, 50), opaque(RED));
        assert_eq!(pixel(&tile, 66, 50), opaque(BLUE));
        for (x, y) in [(28, 50), (71, 50), (50, 38), (50, 61)] {
            assert_eq!(pixel(&tile, x, y), background(), "({x}, {y})");
        }
    }

    #[test]
    fn a_quarter_turn_makes_a_2_by_1_object_occupy_1_by_2() {
        let mut turned = object(2.0, 1.0);
        turned.rotation = Rotation::new(90.0).unwrap();
        let tile = scene_with(turned, 2).whole();
        assert_eq!(pixel(&tile, 50, 33), opaque(RED));
        assert_eq!(pixel(&tile, 50, 66), opaque(BLUE));
        assert_eq!(pixel(&tile, 33, 50), background());
        assert_eq!(pixel(&tile, 66, 50), background());
    }

    #[test]
    fn mirroring_across_swaps_left_and_right() {
        let mut mirrored = object(2.0, 1.0);
        mirrored.flip_x = true;
        let tile = scene_with(mirrored, 2).whole();
        assert_eq!(pixel(&tile, 33, 50), opaque(BLUE));
        assert_eq!(pixel(&tile, 66, 50), opaque(RED));
    }

    #[test]
    fn mirroring_down_swaps_top_and_bottom() {
        let mut mirrored = object(1.0, 2.0);
        mirrored.flip_y = true;
        let tile = scene_with(mirrored, 1).whole();
        assert_eq!(pixel(&tile, 50, 33), opaque(BLUE));
        assert_eq!(pixel(&tile, 50, 66), opaque(RED));
    }

    #[test]
    fn scale_2_doubles_each_side() {
        let mut doubled = object(1.0, 1.0);
        doubled.scale = ObjectScale::new(2.0).unwrap();
        let tile = scene_with(doubled, 2).whole();
        assert_eq!(pixel(&tile, 32, 32), opaque(RED));
        assert_eq!(pixel(&tile, 67, 67), opaque(BLUE));
        assert_eq!(pixel(&tile, 28, 50), background());
    }

    #[test]
    fn object_without_image_is_not_drawn_and_is_counted_once() {
        let mut scene = scene_with(object(2.0, 1.0), 2);
        scene.assets.images.clear();
        assert_eq!(pixel(&scene.whole(), 50, 50), background());
        let report = render_report(&scene.view(), &mut AssetCache::new(&scene.assets));
        assert_eq!(report, RenderReport { missing_objects: 1 });
    }

    #[test]
    fn only_objects_that_would_be_in_the_image_are_counted() {
        let mut far = object(1.0, 1.0);
        far.position = point(40.0, 40.0);
        let mut scene = scene_with(far, 2);
        scene.assets.images.clear();
        let outside = render_report(&scene.view(), &mut AssetCache::new(&scene.assets));
        assert_eq!(outside.missing_objects, 0);
        scene.corner = (38, 38);
        scene.layers = vec![LayerId::FIRST];
        let unchosen = render_report(&scene.view(), &mut AssetCache::new(&scene.assets));
        assert_eq!(unchosen.missing_objects, 0);
    }

    fn with_green_wall_across(mut scene: Scene) -> Scene {
        let wall = Wall::new(
            WallId::from_uuid(uuid::Uuid::from_u128(7)),
            vec![point(0.0, 2.5), point(5.0, 2.5)],
            false,
            WallThickness::new(0.2).unwrap(),
            Paint::Solid(crate::document::Color::rgb(0, 200, 0)),
            Vec::new(),
        );
        let layer = scene.map.layer_mut(LayerId::SECOND).unwrap();
        layer.walls_mut().unwrap().push(wall.unwrap());
        scene.layers.push(LayerId::SECOND);
        scene
    }

    #[test]
    fn layers_of_walls_and_objects_follow_the_order_of_the_document() {
        let mut scene = with_green_wall_across(scene_with(object(2.0, 1.0), 2));
        assert_eq!(pixel(&scene.whole(), 35, 50), opaque(RED), "object on top");
        scene.map.layers_mut().swap(1, 2);
        assert_eq!(pixel(&scene.whole(), 35, 50), GREEN, "wall on top");
    }

    #[test]
    fn turned_object_and_wall_are_identical_in_small_tiles() {
        let mut turned = object(2.7, 1.3);
        turned.rotation = Rotation::new(33.0).unwrap();
        let scene = with_green_wall_across(scene_with(turned, 2));
        let whole = scene.whole();
        for left in (0..100).step_by(7) {
            for top in (0..100).step_by(7) {
                let part = scene.tile(TileRect {
                    x: left,
                    y: top,
                    width: 7.min(100 - left),
                    height: 7.min(100 - top),
                });
                assert_same_pixels(&whole, &part, (left, top));
            }
        }
    }

    fn tinted(red: u8, green: u8, blue: u8, strength: f32) -> PlacedObject {
        let mut object = object(2.0, 1.0);
        object.tint = Some(Tint {
            color: Color::rgb(red, green, blue),
            strength: TintStrength::new(strength).unwrap(),
        });
        object
    }

    /// A cena de [`scene_with`] com os dois pixels da imagem trocados.
    fn scene_of_pixels(object: PlacedObject, pixels: [[u8; 4]; 2]) -> Scene {
        let mut scene = scene_with(object, 2);
        let bytes = png_of(2, &pixels);
        scene.assets.images.insert(asset("mesa"), bytes);
        scene
    }

    #[test]
    fn full_green_tint_turns_a_red_and_blue_image_black() {
        let tile = scene_with(tinted(0, 255, 0, 1.0), 2).whole();
        assert_eq!(pixel(&tile, 33, 50), [0, 0, 0, 255]);
        assert_eq!(pixel(&tile, 66, 50), [0, 0, 0, 255]);
        assert_eq!(pixel(&tile, 28, 50), background());
    }

    #[test]
    fn half_green_tint_halves_the_red_and_blue_channels() {
        let tile = scene_with(tinted(0, 255, 0, 0.5), 2).whole();
        assert_eq!(pixel(&tile, 33, 50), [100, 0, 0, 255]);
        assert_eq!(pixel(&tile, 66, 50), [0, 0, 100, 255]);
    }

    #[test]
    fn tinting_keeps_the_transparency_of_the_image() {
        let pixels = [[200, 100, 50, 0], [200, 100, 50, 128]];
        let tile = scene_of_pixels(tinted(0, 0, 0, 1.0), pixels).whole();
        let black = [[0, 0, 0, 0], [0, 0, 0, 128]];
        let expected = scene_of_pixels(object(2.0, 1.0), black).whole();
        assert_eq!(pixel(&tile, 33, 50), background());
        assert_eq!(pixel(&tile, 66, 50), pixel(&expected, 66, 50));
        assert_ne!(pixel(&tile, 66, 50), background());
    }

    #[test]
    fn tinted_object_is_identical_in_small_tiles() {
        let mut turned = tinted(74, 127, 208, 0.6);
        turned.rotation = Rotation::new(33.0).unwrap();
        let scene = scene_with(turned, 2);
        let whole = scene.whole();
        for left in (0..100).step_by(7) {
            for top in (0..100).step_by(7) {
                let part = scene.tile(TileRect {
                    x: left,
                    y: top,
                    width: 7.min(100 - left),
                    height: 7.min(100 - top),
                });
                assert_same_pixels(&whole, &part, (left, top));
            }
        }
    }
}
