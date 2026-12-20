//! Os objetos das camadas marcadas como tokens: a casa e o tamanho de cada um
//! na grade do Lorkarium, e a imagem de cada desenho diferente.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde::Serialize;

use super::clip::{CellPoint, Frame};
use super::{LorkariumError, limits::Contents};
use crate::document::{
    ExportArea, Layer, LayerId, MapDocument, ObjectRef, ObjectScale, ObjectSize, PlacedObject,
    Rotation, Tint,
};
use crate::export::encode::encode_rgba_webp;
use crate::geometry::PixelsPerCell;
use crate::render::{AssetCache, object_sprite};

/// O menor e o maior lado de um token, em meias casas (0,5 e 10 casas).
const HALF_CELLS: (u8, u8) = (1, 20);
/// O maior lado da imagem de um token, em pixels.
const LONGEST_IMAGE_SIDE: f32 = 512.0;
/// O maior nome de um token.
const LONGEST_NAME: usize = 60;

/// Um objeto que vira token.
pub(super) struct TokenPlan {
    name: String,
    col: u32,
    row: u32,
    /// Largura e altura em meias casas.
    halves: (u8, u8),
    object: PlacedObject,
    opacity: f32,
    /// A imagem dele, entre as diferentes.
    look: usize,
}

/// O que faz duas imagens serem a mesma.
#[derive(PartialEq)]
struct Look {
    asset: ObjectRef,
    size: ObjectSize,
    scale: ObjectScale,
    rotation: Rotation,
    flips: (bool, bool),
    tint: Option<Tint>,
    opacity: f32,
}

/// Os tokens do arquivo e quantas imagens diferentes eles pedem.
#[derive(Default)]
pub(super) struct Tokens {
    pub(super) plans: Vec<TokenPlan>,
    pub(super) looks: usize,
}

#[derive(Debug, Serialize)]
pub(super) struct TokenItem {
    name: String,
    col: u32,
    row: u32,
    width: f64,
    height: f64,
    image: usize,
}

/// As imagens já em base64 e os tokens que apontam para elas.
#[derive(Default)]
pub(super) struct TokenFile {
    pub(super) images: Vec<String>,
    pub(super) items: Vec<TokenItem>,
}

/// Os objetos das camadas de `token_layers` cujo centro cai na área.
pub(super) fn tokens_of(
    map: &MapDocument,
    chosen: &[LayerId],
    token_layers: &[LayerId],
    area: ExportArea,
) -> Tokens {
    let frame = Frame::of(area);
    let mut looks: Vec<Look> = Vec::new();
    let mut plans = Vec::new();
    for layer in token_layers_of(map, chosen, token_layers) {
        let inside = layer.objects().iter().filter_map(|object| {
            let center = frame.local(object.position);
            frame.contains(center).then_some((object, center))
        });
        for (number, (object, center)) in inside.enumerate() {
            let look = index_of(&mut looks, look_of(object, layer));
            plans.push(plan(object, center, area, layer, number + 1, look));
        }
    }
    Tokens {
        plans,
        looks: looks.len(),
    }
}

fn token_layers_of<'a>(
    map: &'a MapDocument,
    chosen: &'a [LayerId],
    token_layers: &'a [LayerId],
) -> impl Iterator<Item = &'a Layer> {
    map.layers().iter().filter(|layer| {
        let id = layer.id();
        chosen.contains(&id) && token_layers.contains(&id) && layer.opacity().get() > 0.0
    })
}

fn look_of(object: &PlacedObject, layer: &Layer) -> Look {
    Look {
        asset: object.asset.clone(),
        size: object.size,
        scale: object.scale,
        rotation: object.rotation,
        flips: (object.flip_x, object.flip_y),
        tint: object.tint,
        opacity: layer.opacity().get(),
    }
}

fn index_of(looks: &mut Vec<Look>, look: Look) -> usize {
    if let Some(found) = looks.iter().position(|known| *known == look) {
        return found;
    }
    looks.push(look);
    looks.len() - 1
}

#[expect(
    clippy::too_many_arguments,
    reason = "o objeto, onde ele está e como se chama"
)]
fn plan(
    object: &PlacedObject,
    center: CellPoint,
    area: ExportArea,
    layer: &Layer,
    number: usize,
    look: usize,
) -> TokenPlan {
    let bounds = object.bounds();
    let width = halves(bounds.max().x() - bounds.min().x(), area.columns());
    let height = halves(bounds.max().y() - bounds.min().y(), area.rows());
    let suffix = format!(" {number}");
    let room = LONGEST_NAME.saturating_sub(suffix.len());
    let name: String = layer.name().as_str().chars().take(room).collect();
    TokenPlan {
        name: format!("{name}{suffix}"),
        col: corner(center[0], width, area.columns()),
        row: corner(center[1], height, area.rows()),
        halves: (width, height),
        object: object.clone(),
        opacity: layer.opacity().get(),
        look,
    }
}

/// O menor número de meias casas que cobre `cells`, dentro dos tetos do token e
/// da grade.
fn halves(cells: f32, grid: u32) -> u8 {
    let most = u32::from(HALF_CELLS.1).min(grid.saturating_mul(2));
    let most = u8::try_from(most).unwrap_or(HALF_CELLS.1);
    (HALF_CELLS.0..most)
        .find(|&count| f32::from(count) / 2.0 >= cells - 0.01)
        .unwrap_or(most)
}

/// A primeira casa de um lado, com o token centrado o mais perto do objeto e
/// sem sair da grade.
fn corner(center: f64, halves: u8, grid: u32) -> u32 {
    let side = f64::from(halves) / 2.0;
    let last = grid.saturating_sub(u32::from(halves).div_ceil(2));
    let wanted = center - side / 2.0;
    (0..last)
        .find(|&cell| wanted < f64::from(cell) + 0.5)
        .unwrap_or(last)
}

/// Desenha cada imagem uma vez; objeto sem imagem não vira token.
pub(super) fn draw_tokens(
    contents: &Contents,
    assets: &mut AssetCache<'_>,
) -> Result<TokenFile, LorkariumError> {
    let mut file = TokenFile::default();
    let mut drawn: Vec<Option<usize>> = vec![None; contents.tokens.looks];
    for plan in &contents.tokens.plans {
        let Some(slot) = drawn.get_mut(plan.look) else {
            continue;
        };
        if slot.is_none() {
            let image = image_of(plan, contents.pixels_per_cell, assets)?;
            *slot = image.map(|encoded| {
                file.images.push(encoded);
                file.images.len() - 1
            });
        }
        if let Some(image) = *slot {
            file.items.push(item(plan, image));
        }
    }
    Ok(file)
}

fn item(plan: &TokenPlan, image: usize) -> TokenItem {
    TokenItem {
        name: plan.name.clone(),
        col: plan.col,
        row: plan.row,
        width: f64::from(plan.halves.0) / 2.0,
        height: f64::from(plan.halves.1) / 2.0,
        image,
    }
}

/// O WebP em base64 do token; objeto maior que o token encolhe para caber.
fn image_of(
    plan: &TokenPlan,
    background: PixelsPerCell,
    assets: &mut AssetCache<'_>,
) -> Result<Option<String>, LorkariumError> {
    let (width, height) = (
        f32::from(plan.halves.0) / 2.0,
        f32::from(plan.halves.1) / 2.0,
    );
    let sharp = background.get().min(LONGEST_IMAGE_SIDE / width.max(height));
    let bounds = plan.object.bounds();
    let fit = (width / (bounds.max().x() - bounds.min().x()))
        .min(height / (bounds.max().y() - bounds.min().y()))
        .min(1.0);
    let frame = (pixels(width * sharp), pixels(height * sharp));
    let scale = PixelsPerCell::clamped(sharp * fit);
    let Some(mut sprite) = object_sprite(&plan.object, assets, frame, scale) else {
        return Ok(None);
    };
    faded(&mut sprite.rgba, plan.opacity);
    let webp = encode_rgba_webp(sprite.width, sprite.height, &sprite.rgba)?;
    Ok(Some(STANDARD.encode(webp)))
}

/// O inteiro mais próximo, sem `as`, que truncaria calado.
fn pixels(length: f32) -> u16 {
    let most = u16::try_from(512_u32).unwrap_or(u16::MAX);
    (1..most)
        .find(|&step| length < f32::from(step) + 0.5)
        .unwrap_or(most)
}

/// A opacidade da camada vai no alfa: o token não tem opacidade própria.
fn faded(rgba: &mut [u8], opacity: f32) {
    if opacity >= 1.0 {
        return;
    }
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let alpha = f32::from(pixel[3]) * opacity;
        pixel[3] = (0..u8::MAX)
            .find(|&step| alpha < f32::from(step) + 0.5)
            .unwrap_or(u8::MAX);
    }
}

#[cfg(test)]
mod tests;
