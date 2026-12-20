//! Um objeto sozinho sobre fundo transparente, para virar arquivo à parte: a
//! imagem com o giro, o espelhamento e a tinta dele.

use tiny_skia::Pixmap;

use super::assets::AssetCache;
use super::canvas::{PixelRect, Projection};
use super::{Surface, objects};
use crate::document::PlacedObject;
use crate::geometry::{PixelsPerCell, WorldPoint};

/// O desenho de um objeto, em RGBA sem o alfa multiplicado.
pub(crate) struct Sprite {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) rgba: Vec<u8>,
}

/// Desenha `object` no centro de um quadro de `width` × `height` pixels a
/// `pixels_per_cell`. `None` sem a imagem do objeto ou com o quadro vazio.
pub(crate) fn object_sprite(
    object: &PlacedObject,
    assets: &mut AssetCache<'_>,
    (width, height): (u16, u16),
    pixels_per_cell: PixelsPerCell,
) -> Option<Sprite> {
    assets.image(&object.asset)?;
    let mut pixmap = Pixmap::new(u32::from(width), u32::from(height))?;
    let projection = centered(object.position, (width, height), pixels_per_cell)?;
    let region = PixelRect {
        x0: 0,
        y0: 0,
        x1: i32::from(width),
        y1: i32::from(height),
    };
    let mut surface = Surface::new(projection, region, &mut pixmap);
    objects::draw(&mut surface, std::slice::from_ref(object), assets);
    Some(Sprite {
        width: u32::from(width),
        height: u32::from(height),
        rgba: straight(&pixmap),
    })
}

/// A projeção que põe `center` no meio do quadro.
fn centered(
    center: WorldPoint,
    (width, height): (u16, u16),
    pixels_per_cell: PixelsPerCell,
) -> Option<Projection> {
    let half = |side: u16| f32::from(side) / pixels_per_cell.get() / 2.0;
    let corner = WorldPoint::new(center.x() - half(width), center.y() - half(height)).ok()?;
    Some(Projection {
        corner,
        pixels_per_cell,
    })
}

fn straight(pixmap: &Pixmap) -> Vec<u8> {
    let pixels = pixmap.pixels().iter();
    pixels
        .flat_map(|pixel| {
            let color = pixel.demultiply();
            [color.red(), color.green(), color.blue(), color.alpha()]
        })
        .collect()
}
