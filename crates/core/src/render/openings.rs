//! Porta e janela: o sprite da abertura nas fatias de `opening_layout`, com os
//! batentes por cima. Sem a imagem, um retângulo do vão pela espessura da
//! parede: a folha fechada ou o vidro com a linha central.

use tiny_skia::{Path, PathBuilder};

use super::Surface;
use super::assets::AssetCache;
use super::canvas::Projection;
use super::objects::sample;
use super::paint::{Ink, Mips};
use super::path::{outline_of, polyline};
use super::walls::thickness_of;
use crate::document::{Color, Opening, OpeningKind, Wall, WallSegment};
use crate::geometry::{OpeningLayout, PixelsPerCell, SpriteSlice, WorldPoint, opening_layout};

/// A folha e o vidro do retângulo sem sprite, nas cores de porta e de janela
/// que o mapa sempre usou; o tema do app não as declara.
const DOOR_COLOR: Color = Color::rgb(0x8b, 0x6a, 0x46);
const GLASS_COLOR: Color = Color::rgb(0x9f, 0xc4, 0xcf);

/// Contorno na escala padrão; nas outras, proporcional.
const EDGE_PX_AT_DEFAULT_SCALE: f32 = 1.5;

/// O vão na imagem: o centro, a direção do segmento e as meias medidas.
#[derive(Clone, Copy)]
struct Gap {
    center: (f32, f32),
    along: (f32, f32),
    half_length: f32,
    half_thickness: f32,
}

impl Gap {
    fn of(wall: &Wall, segment: WallSegment, opening: &Opening, projection: Projection) -> Self {
        let (start_x, start_y) = projection.point(segment.start);
        let (end_x, end_y) = projection.point(segment.end);
        let (dx, dy) = (end_x - start_x, end_y - start_y);
        let at = opening.center.get();
        let length = dx.hypot(dy);
        Self {
            center: (start_x + dx * at, start_y + dy * at),
            along: (dx / length, dy / length),
            half_length: opening.width.get() * projection.zoom() / 2.0,
            half_thickness: thickness_of(wall, projection) / 2.0,
        }
    }

    /// O ponto a `along` do centro no segmento e a `across` para o lado.
    fn point(self, along: f32, across: f32) -> (f32, f32) {
        let (x, y) = self.along;
        (
            self.center.0 + x * along - y * across,
            self.center.1 + y * along + x * across,
        )
    }

    fn leaf(self) -> Option<Path> {
        let (length, thickness) = (self.half_length, self.half_thickness);
        let mut path = PathBuilder::new();
        let (x, y) = self.point(-length, -thickness);
        path.move_to(x, y);
        for (along, across) in [
            (length, -thickness),
            (length, thickness),
            (-length, thickness),
        ] {
            let (x, y) = self.point(along, across);
            path.line_to(x, y);
        }
        path.close();
        path.finish()
    }

    fn centre_line(self) -> Option<Path> {
        let mut path = PathBuilder::new();
        let (x, y) = self.point(-self.half_length, 0.0);
        path.move_to(x, y);
        let (x, y) = self.point(self.half_length, 0.0);
        path.line_to(x, y);
        path.finish()
    }
}

/// Uma fatia já em pixels: o canto e os dois lados do quadro unitário.
struct Patch {
    origin: (f64, f64),
    across: (f64, f64),
    down: (f64, f64),
    from: f64,
    to: f64,
}

impl Patch {
    fn of(slice: &SpriteSlice, projection: Projection) -> Self {
        let [ux, uy, vx, vy, left, top] = slice.transform.map(f64::from);
        let zoom = f64::from(projection.zoom());
        let corner = projection.corner;
        Self {
            origin: (
                (left - f64::from(corner.x())) * zoom,
                (top - f64::from(corner.y())) * zoom,
            ),
            across: (ux * zoom, uy * zoom),
            down: (vx * zoom, vy * zoom),
            from: f64::from(slice.from),
            to: f64::from(slice.to),
        }
    }

    /// O centro do pixel `(x, y)` no quadro unitário.
    fn unit(&self, x: i32, y: i32) -> (f64, f64) {
        let dx = f64::from(x) + 0.5 - self.origin.0;
        let dy = f64::from(y) + 0.5 - self.origin.1;
        let (across, down) = (self.across, self.down);
        let area = across.0 * down.1 - across.1 * down.0;
        (
            (dx * down.1 - dy * down.0) / area,
            (across.0 * dy - across.1 * dx) / area,
        )
    }

    /// A largura em pixels que a imagem inteira teria na densidade desta
    /// fatia, pelo lado mais denso.
    fn image_side(&self, aspect: f64) -> f64 {
        let along = self.across.0.hypot(self.across.1) / (self.to - self.from);
        along.max(self.down.0.hypot(self.down.1) * aspect)
    }
}

/// A cor do pixel pela fatia em que ele cai; na borda, pela mais próxima.
fn sprite_color(patches: &[Patch], image: &Mips, x: i32, y: i32) -> [u8; 4] {
    let outside = |unit: f64| (-unit).max(unit - 1.0).max(0.0);
    let distance = |(along, down): (f64, f64)| outside(along) + outside(down);
    let nearest = patches
        .iter()
        .map(|patch| (patch, patch.unit(x, y)))
        .min_by(|(_, left), (_, right)| distance(*left).total_cmp(&distance(*right)));
    let Some((patch, (along, down))) = nearest else {
        return [0; 4];
    };
    let full = image.level_for(f64::MAX);
    let aspect = f64::from(full.width) / f64::from(full.height);
    let bitmap = image.level_for(patch.image_side(aspect));
    let across = patch.from + along.clamp(0.0, 1.0) * (patch.to - patch.from);
    sample(bitmap, (across, down))
}

fn quad(path: &mut PathBuilder, corners: [WorldPoint; 4], projection: Projection) {
    polyline(path, &corners, projection);
    path.close();
}

/// As fatias num caminho só: com uma por vez, a emenda entre elas apareceria.
fn outline_of_slices(slices: &[SpriteSlice], projection: Projection) -> Option<Path> {
    let mut path = PathBuilder::new();
    for slice in slices {
        let unit = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
        let corners = unit.map(|(across, down)| slice.at(across, down).ok());
        if let [Some(first), Some(second), Some(third), Some(fourth)] = corners {
            quad(&mut path, [first, second, third, fourth], projection);
        }
    }
    path.finish()
}

fn draw_sprite(surface: &mut Surface<'_>, layout: &OpeningLayout, image: &Mips, jamb: Color) {
    let projection = surface.projection;
    let slices = layout.slices.iter();
    let patches: Vec<Patch> = slices.map(|slice| Patch::of(slice, projection)).collect();
    if let Some(leaves) = outline_of_slices(&layout.slices, projection) {
        surface.paint(&leaves, |x, y| sprite_color(&patches, image, x, y));
    }
    let mut jambs = PathBuilder::new();
    for corners in layout.jambs {
        quad(&mut jambs, corners, projection);
    }
    if let Some(jambs) = jambs.finish() {
        surface.fill(&jambs, &Ink::solid(jamb));
    }
}

pub(super) fn draw(surface: &mut Surface<'_>, wall: &Wall, assets: &mut AssetCache<'_>) {
    let segments: Vec<WallSegment> = wall.segments().collect();
    let edge = wall.paint().fallback_color();
    for opening in wall.openings() {
        let sprite = assets.sprite(opening.sprite);
        if let Some((image, layout)) = sprite.zip(opening_layout(wall, opening)) {
            draw_sprite(surface, &layout, &image, edge);
            continue;
        }
        // A `Wall` garante o índice; sem o segmento não há onde desenhar.
        if let Some(segment) = segments.get(opening.segment) {
            let gap = Gap::of(wall, *segment, opening, surface.projection);
            draw_flat(surface, gap, opening.kind, edge);
        }
    }
}

fn draw_flat(surface: &mut Surface<'_>, gap: Gap, kind: OpeningKind, edge: Color) {
    let Some(leaf) = gap.leaf() else {
        return;
    };
    let (fill, line) = match kind {
        OpeningKind::Door => (DOOR_COLOR, None),
        OpeningKind::Window => (GLASS_COLOR, gap.centre_line()),
    };
    surface.fill(&leaf, &Ink::solid(fill));
    let scale = surface.projection.zoom() / PixelsPerCell::DEFAULT.get();
    let width = EDGE_PX_AT_DEFAULT_SCALE * scale;
    for stroked in [Some(leaf), line].into_iter().flatten() {
        if let Some(outline) = outline_of(&stroked, width) {
            surface.fill(&outline, &Ink::solid(edge));
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::document::{
        LayerId, Opening, OpeningId, OpeningKind, OpeningSprite, OpeningWidth, Paint,
        SegmentFraction, Wall, WallId, WallThickness,
    };
    use crate::render::TileRect;
    use crate::render::tests::{RED, Scene, assert_same_pixels, opaque, pixel, point};
    use crate::texture::png_of;

    const DOOR_PIXEL: [u8; 4] = [0x8b, 0x6a, 0x46, 255];
    const GLASS_PIXEL: [u8; 4] = [0x9f, 0xc4, 0xcf, 255];

    fn centered(kind: OpeningKind) -> Opening {
        Opening {
            id: OpeningId::from_uuid(uuid::Uuid::from_u128(3)),
            kind,
            segment: 0,
            center: SegmentFraction::MIDDLE,
            width: OpeningWidth::DEFAULT,
            sprite: OpeningSprite::default_for(kind),
            open: false,
            flip_x: false,
            flip_y: false,
        }
    }

    /// Parede de 5 células com uma abertura de 1 célula no meio.
    fn scene_with(kind: OpeningKind, from: (f32, f32), to: (f32, f32)) -> Scene {
        let wall = Wall::new(
            WallId::from_uuid(uuid::Uuid::from_u128(7)),
            vec![point(from.0, from.1), point(to.0, to.1)],
            false,
            WallThickness::new(0.5).unwrap(),
            Paint::Solid(RED),
            vec![centered(kind)],
        );
        let mut scene = Scene::of(vec![]);
        let layer = scene.map.layer_mut(LayerId::SECOND).unwrap();
        layer.walls_mut().unwrap().push(wall.unwrap());
        scene.layers = vec![LayerId::SECOND];
        scene
    }

    #[test]
    fn door_takes_the_place_of_the_wall_in_the_gap() {
        let tile = scene_with(OpeningKind::Door, (0.0, 2.5), (5.0, 2.5)).whole();
        assert_eq!(pixel(&tile, 50, 48), DOOR_PIXEL);
        assert_eq!(pixel(&tile, 50, 52), DOOR_PIXEL);
        assert_eq!(pixel(&tile, 37, 50), opaque(RED));
        assert_eq!(pixel(&tile, 62, 50), opaque(RED));
    }

    #[test]
    fn door_turns_with_its_segment() {
        let tile = scene_with(OpeningKind::Door, (2.5, 0.0), (2.5, 5.0)).whole();
        assert_eq!(pixel(&tile, 48, 50), DOOR_PIXEL);
        assert_eq!(pixel(&tile, 50, 42), DOOR_PIXEL);
        assert_eq!(pixel(&tile, 50, 37), opaque(RED));
    }

    #[test]
    fn window_has_a_centre_line_over_the_glass() {
        let tile = scene_with(OpeningKind::Window, (0.0, 2.525), (5.0, 2.525)).whole();
        assert_eq!(pixel(&tile, 50, 47), GLASS_PIXEL);
        assert_eq!(pixel(&tile, 50, 53), GLASS_PIXEL);
        let [_, green, ..] = pixel(&tile, 50, 50);
        assert!(green < GLASS_PIXEL[1] - 40, "{green}");
    }

    #[test]
    fn door_has_no_centre_line() {
        let tile = scene_with(OpeningKind::Door, (0.0, 2.525), (5.0, 2.525)).whole();
        assert_eq!(pixel(&tile, 50, 50), DOOR_PIXEL);
    }

    #[test]
    fn leaf_is_outlined_with_the_fallback_color_of_the_wall() {
        let tile = scene_with(OpeningKind::Door, (0.0, 2.5), (5.0, 2.5)).whole();
        let [red, green, ..] = pixel(&tile, 50, 45);
        assert!(
            red > DOOR_PIXEL[0] && green < DOOR_PIXEL[1],
            "{red} {green}"
        );
    }

    const LEFT: [u8; 4] = [10, 200, 10, 255];
    const RIGHT: [u8; 4] = [10, 10, 200, 255];

    /// Porta de 2 células com um sprite de teste: verde na metade da dobradiça,
    /// azul na outra.
    fn dressed(change: impl FnOnce(&mut Opening)) -> Scene {
        let mut door = centered(OpeningKind::Door);
        door.width = OpeningWidth::new(2.0).unwrap();
        change(&mut door);
        let sprite = door.sprite;
        let wall = Wall::new(
            WallId::from_uuid(uuid::Uuid::from_u128(7)),
            vec![point(0.0, 2.5), point(5.0, 2.5)],
            false,
            WallThickness::new(0.5).unwrap(),
            Paint::Solid(RED),
            vec![door],
        );
        let mut scene = Scene::of(vec![]);
        let layer = scene.map.layer_mut(LayerId::SECOND).unwrap();
        layer.walls_mut().unwrap().push(wall.unwrap());
        scene.layers = vec![LayerId::SECOND];
        let art = png_of(4, &[LEFT, LEFT, RIGHT, RIGHT]);
        scene.assets.sprites.insert(sprite, art);
        scene
    }

    #[test]
    fn sprite_replaces_the_flat_leaf_and_passes_the_wall_thickness() {
        let tile = dressed(|_| {}).whole();
        // Vão de x = 30 a 70 px; altura (0,5 + 0,36) x 20 = 17,2 px em torno de 50.
        assert_eq!(pixel(&tile, 40, 50), LEFT);
        assert_eq!(pixel(&tile, 60, 50), RIGHT);
        assert_eq!(pixel(&tile, 40, 43), LEFT);
    }

    #[test]
    fn jambs_are_painted_with_the_wall_color_over_the_ends_of_the_sprite() {
        let tile = dressed(|_| {}).whole();
        assert_eq!(pixel(&tile, 30, 50), opaque(RED));
        assert_eq!(pixel(&tile, 69, 50), opaque(RED));
        assert_eq!(pixel(&tile, 32, 50), LEFT);
    }

    #[test]
    fn mirrored_door_draws_the_hinge_half_at_the_other_end() {
        let tile = dressed(|door| door.flip_x = true).whole();
        assert_eq!(pixel(&tile, 40, 50), RIGHT);
        assert_eq!(pixel(&tile, 60, 50), LEFT);
    }

    #[test]
    fn open_door_leaves_the_gap_free_and_stands_out_of_the_wall() {
        let tile = dressed(|door| door.open = true).whole();
        let background = opaque(crate::document::MAP_BACKGROUND_DEFAULT);
        assert_eq!(pixel(&tile, 50, 50), background);
        assert_eq!(pixel(&tile, 30, 60), LEFT);
        assert_eq!(pixel(&tile, 30, 80), RIGHT);
    }

    #[test]
    fn sprite_is_identical_in_small_tiles() {
        let scene = dressed(|door| door.open = true);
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
