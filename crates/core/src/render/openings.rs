//! Porta e janela: um retângulo do vão pela espessura da parede, girado com o
//! segmento. A porta é a folha fechada; a janela, o vidro com a linha central.

use tiny_skia::{Path, PathBuilder};

use super::Surface;
use super::canvas::Projection;
use super::paint::Ink;
use super::path::outline_of;
use super::walls::thickness_of;
use crate::document::{Color, Opening, OpeningKind, Wall, WallSegment};
use crate::geometry::PixelsPerCell;

/// Os valores de `--color-map-door` e `--color-map-glass` do tema.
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

pub(super) fn draw(surface: &mut Surface<'_>, wall: &Wall) {
    let segments: Vec<WallSegment> = wall.segments().collect();
    for opening in wall.openings() {
        // A `Wall` garante o índice; sem o segmento não há onde desenhar.
        if let Some(segment) = segments.get(opening.segment) {
            let gap = Gap::of(wall, *segment, opening, surface.projection);
            draw_one(surface, gap, opening.kind, wall.paint().fallback_color());
        }
    }
}

fn draw_one(surface: &mut Surface<'_>, gap: Gap, kind: OpeningKind, edge: Color) {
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
        LayerId, Opening, OpeningId, OpeningKind, OpeningWidth, Paint, SegmentFraction, Wall,
        WallId, WallThickness,
    };
    use crate::render::tests::{RED, Scene, opaque, pixel, point};

    const DOOR_PIXEL: [u8; 4] = [0x8b, 0x6a, 0x46, 255];
    const GLASS_PIXEL: [u8; 4] = [0x9f, 0xc4, 0xcf, 255];

    /// Parede de 5 células com uma abertura de 1 célula no meio.
    fn scene_with(kind: OpeningKind, from: (f32, f32), to: (f32, f32)) -> Scene {
        let opening = Opening {
            id: OpeningId::from_uuid(uuid::Uuid::from_u128(3)),
            kind,
            segment: 0,
            center: SegmentFraction::MIDDLE,
            width: OpeningWidth::DEFAULT,
        };
        let wall = Wall::new(
            WallId::from_uuid(uuid::Uuid::from_u128(7)),
            vec![point(from.0, from.1), point(to.0, to.1)],
            false,
            WallThickness::new(0.5).unwrap(),
            Paint::Solid(RED),
            vec![opening],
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
}
