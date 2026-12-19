//! A tinta de um pixel: cor lisa, ou textura em ladrilhos presos à origem do
//! mundo. A amostra sai só da posição do pixel na imagem, então não muda com o
//! ladrilho que se desenha.

use std::rc::Rc;

use super::assets::AssetCache;
use super::canvas::Projection;
use crate::document::{Color, Paint, Rotation, TextureOffset, TextureScale};
use crate::texture::Bitmap;

/// A textura e as reduções dela pela metade, para o ladrilho menor que a
/// imagem não pular texels.
pub(super) struct Mips {
    levels: Vec<Bitmap>,
}

impl Mips {
    pub(super) fn of(full: Bitmap) -> Self {
        let mut levels = vec![full];
        while let Some(next) = levels.last().and_then(halved) {
            levels.push(next);
        }
        Self { levels }
    }

    /// A menor redução que ainda tem um texel ou mais por pixel do ladrilho.
    pub(super) fn level_for(&self, tile_side: f64) -> &Bitmap {
        let fits = |level: &&Bitmap| f64::from(level.width.max(level.height)) >= tile_side;
        let smallest = self.levels.iter().rev().find(fits);
        smallest.unwrap_or(&self.levels[0])
    }
}

/// `None` quando a imagem já é de 1 pixel.
fn halved(source: &Bitmap) -> Option<Bitmap> {
    if source.width < 2 && source.height < 2 {
        return None;
    }
    let (width, height) = ((source.width / 2).max(1), (source.height / 2).max(1));
    let pixels = (0..height)
        .flat_map(|y| (0..width).map(move |x| averaged(source, x * 2, y * 2)))
        .collect();
    Some(Bitmap {
        width,
        height,
        pixels,
    })
}

fn averaged(source: &Bitmap, x: u32, y: u32) -> [u8; 4] {
    let right = (x + 1).min(source.width - 1);
    let below = (y + 1).min(source.height - 1);
    let four = [(x, y), (right, y), (x, below), (right, below)].map(|(x, y)| texel(source, x, y));
    std::array::from_fn(|channel| {
        let sum: u16 = four.iter().map(|pixel| u16::from(pixel[channel])).sum();
        u8::try_from((sum + 2) / 4).unwrap_or(u8::MAX)
    })
}

pub(super) fn texel(bitmap: &Bitmap, x: u32, y: u32) -> [u8; 4] {
    let at = u64::from(y) * u64::from(bitmap.width) + u64::from(x);
    let found = usize::try_from(at)
        .ok()
        .and_then(|at| bitmap.pixels.get(at));
    found.copied().unwrap_or_default()
}

/// De onde sai a cor de cada pixel.
pub(super) enum Ink {
    Solid([u8; 4]),
    Texture(TextureTile),
}

/// Um ladrilho de textura: o lado dele em pixels, o canto da imagem contado a
/// partir da origem deslocada da textura, em pixels, e o seno e o cosseno do
/// giro.
pub(super) struct TextureTile {
    mips: Rc<Mips>,
    side: f64,
    corner: (f64, f64),
    turn: (f64, f64),
}

impl Ink {
    /// A tinta de `paint`; textura ausente cai na cor de reserva.
    pub(super) fn of(paint: &Paint, assets: &mut AssetCache<'_>, projection: Projection) -> Self {
        let Paint::Texture {
            texture,
            scale,
            rotation,
            offset,
            ..
        } = paint
        else {
            return Self::solid(paint.fallback_color());
        };
        match assets.mips(texture) {
            Some(mips) => {
                let tile = TextureTile::new(mips, *scale, projection);
                Self::Texture(tile.moved(*offset, projection).turned(*rotation))
            }
            None => Self::solid(paint.fallback_color()),
        }
    }

    pub(super) fn solid(color: Color) -> Self {
        Self::Solid([color.red(), color.green(), color.blue(), 255])
    }

    /// A cor, pré-multiplicada, no centro do pixel `(x, y)` da imagem.
    pub(super) fn at(&self, x: i32, y: i32) -> [u8; 4] {
        match self {
            Self::Solid(color) => *color,
            Self::Texture(tile) => tile.at(x, y),
        }
    }
}

impl TextureTile {
    fn new(mips: Rc<Mips>, scale: TextureScale, projection: Projection) -> Self {
        let zoom = f64::from(projection.zoom());
        let corner = projection.corner;
        Self {
            mips,
            side: f64::from(scale.get()) * zoom,
            corner: (f64::from(corner.x()) * zoom, f64::from(corner.y()) * zoom),
            turn: (0.0, 1.0),
        }
    }

    fn moved(mut self, offset: TextureOffset, projection: Projection) -> Self {
        let zoom = f64::from(projection.zoom());
        self.corner.0 -= f64::from(offset.x()) * zoom;
        self.corner.1 -= f64::from(offset.y()) * zoom;
        self
    }

    fn turned(mut self, rotation: Rotation) -> Self {
        self.turn = f64::from(rotation.degrees()).to_radians().sin_cos();
        self
    }

    /// O centro do pixel `(x, y)` nos eixos do ladrilho: o giro desfeito.
    fn on_tile(&self, x: i32, y: i32) -> (f64, f64) {
        let across = self.corner.0 + f64::from(x) + 0.5;
        let down = self.corner.1 + f64::from(y) + 0.5;
        let (sin, cos) = self.turn;
        (cos * across + sin * down, cos * down - sin * across)
    }

    /// Amostra bilinear que dá a volta na borda da imagem.
    fn at(&self, x: i32, y: i32) -> [u8; 4] {
        let bitmap = self.mips.level_for(self.side);
        let across = |pixel: f64, texels: u32| {
            let along = (pixel / self.side).rem_euclid(1.0);
            neighbours(along * f64::from(texels) - 0.5, texels)
        };
        let (along_x, along_y) = self.on_tile(x, y);
        let (left, right, to_right) = across(along_x, bitmap.width);
        let (above, below, to_below) = across(along_y, bitmap.height);
        let row = |line: u32| {
            let from = texel(bitmap, left, line);
            mixed(from, texel(bitmap, right, line), to_right)
        };
        mixed(row(above), row(below), to_below)
    }
}

/// Os dois texels em volta de `at` e o peso do segundo, de 0 a 256.
fn neighbours(at: f64, texels: u32) -> (u32, u32, u16) {
    let first = at.floor();
    let weight = fixed((at - first) * 256.0);
    let before = if first < 0.0 {
        texels - 1
    } else {
        u32::from(fixed(first)).min(texels - 1)
    };
    (before, (before + 1) % texels, weight)
}

/// Float não negativo e pequeno (peso ou índice de texel) → inteiro.
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "preso à faixa do u16; textura não passa de 2048 texels de lado"
)]
pub(super) fn fixed(value: f64) -> u16 {
    value.clamp(0.0, f64::from(u16::MAX)) as u16
}

pub(super) fn mixed(from: [u8; 4], to: [u8; 4], weight: u16) -> [u8; 4] {
    std::array::from_fn(|at| {
        let weight = u32::from(weight);
        let sum = u32::from(from[at]) * (256 - weight) + u32::from(to[at]) * weight;
        u8::try_from((sum + 128) / 256).unwrap_or(u8::MAX)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{AreaFill, ShapeId, TextureId, TextureRef};
    use crate::render::Tile;
    use crate::render::tests::{PPC, Scene, pixel, rect};
    use crate::texture::png_of;

    fn bitmap(width: u32, pixels: &[u8]) -> Bitmap {
        let height = u32::try_from(pixels.len()).unwrap() / width;
        let pixels = pixels.iter().map(|&grey| [grey, grey, grey, 255]).collect();
        Bitmap {
            width,
            height,
            pixels,
        }
    }

    #[test]
    fn mips_go_down_to_one_pixel_averaging_four_texels() {
        let mips = Mips::of(bitmap(2, &[0, 100, 100, 200]));
        assert_eq!(mips.levels.len(), 2);
        assert_eq!(mips.levels[1].pixels, [[100, 100, 100, 255]]);
    }

    #[test]
    fn the_level_is_the_smallest_with_a_texel_per_pixel() {
        let mips = Mips::of(bitmap(8, &[0; 64]));
        assert_eq!(mips.level_for(3.0).width, 4);
        assert_eq!(mips.level_for(4.0).width, 4);
        assert_eq!(mips.level_for(100.0).width, 8);
    }

    #[test]
    fn neighbours_wrap_around_both_edges() {
        assert_eq!(neighbours(-0.25, 4), (3, 0, 192));
        assert_eq!(neighbours(3.5, 4), (3, 0, 128));
    }

    /// Um ladrilho de 2 células (40 px) com um tom em cada quadrante, numa
    /// forma que cobre a área de 4 x 4 células com a origem do mundo no meio.
    fn quadrants(rotation: f32, offset: (f32, f32)) -> Tile {
        let texture = TextureRef::Builtin {
            id: TextureId::new("quadrantes").unwrap(),
        };
        let paint = Paint::Texture {
            texture: texture.clone(),
            scale: TextureScale::new(2.0).unwrap(),
            fallback: Color::rgb(1, 2, 3),
            rotation: Rotation::new(rotation).unwrap(),
            offset: TextureOffset::new(offset.0, offset.1).unwrap(),
        };
        let pixels = [10, 80, 160, 240].map(|grey| [grey, grey, grey, 255]);
        let id = ShapeId::from_uuid(uuid::Uuid::from_u128(1));
        let shape = rect(-2.0, -2.0, 2.0, 2.0);
        let mut scene = Scene::of(vec![AreaFill::new(id, shape, Some(paint), None)]);
        scene.assets.textures.insert(texture, png_of(2, &pixels));
        (scene.corner, scene.cells) = ((-2, -2), (4, 4));
        scene.whole()
    }

    /// Pixels do interior, longe da borda suavizada da forma.
    fn inner() -> impl Iterator<Item = (u32, u32)> {
        let side = 4 * PPC - 1;
        (1..side).flat_map(move |x| (1..side).map(move |y| (x, y)))
    }

    /// O cosseno de 90° não é zero exato: o peso bilinear pode arredondar um
    /// nível para o outro lado.
    fn assert_near(found: [u8; 4], expected: [u8; 4], at: (u32, u32)) {
        let near = found.iter().zip(expected).all(|(a, b)| a.abs_diff(b) <= 1);
        assert!(near, "{at:?}: {found:?} != {expected:?}");
    }

    #[test]
    fn offset_moves_the_tile_by_that_many_cells() {
        let (plain, moved) = (quadrants(0.0, (0.0, 0.0)), quadrants(0.0, (0.5, 0.0)));
        let shift = PPC / 2;
        for (x, y) in inner().filter(|&(x, _)| x > shift) {
            assert_eq!(
                pixel(&moved, x, y),
                pixel(&plain, x - shift, y),
                "({x}, {y})"
            );
        }
    }

    #[test]
    fn offset_of_one_whole_tile_looks_like_no_offset() {
        let plain = quadrants(0.0, (0.0, 0.0));
        assert_eq!(quadrants(0.0, (2.0, -2.0)).rgba(), plain.rgba());
    }

    #[test]
    fn quarter_turn_samples_the_tile_turned_back_around_the_world_origin() {
        let (plain, turned) = (quadrants(0.0, (0.0, 0.0)), quadrants(90.0, (0.0, 0.0)));
        // R(-90) leva (x, y) a (y, -x); a origem do mundo é o pixel 40.
        for (x, y) in inner() {
            assert_near(pixel(&turned, x, y), pixel(&plain, y, 79 - x), (x, y));
        }
    }

    #[test]
    fn turn_happens_around_the_displaced_origin() {
        let (plain, turned) = (quadrants(0.0, (0.0, 0.0)), quadrants(90.0, (0.5, 0.0)));
        // (x - 10, y) girado: (y, 10 - x), em pixels contados da origem.
        for (x, y) in inner().filter(|&(x, _)| x > 10) {
            assert_near(pixel(&turned, x, y), pixel(&plain, y, 89 - x), (x, y));
        }
    }
}
