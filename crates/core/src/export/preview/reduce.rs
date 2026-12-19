//! A redução por média de bloco: cada pixel do destino é a média dos pixels da
//! imagem grande que caem nele, somados ladrilho a ladrilho.

use super::super::compose::{Picture, reserved};
use super::super::{ExportError, ImageSize};
use crate::render::{AssetCache, RenderView, TileRect, render_tile};

/// Lado dos ladrilhos desenhados.
const TILE_SIDE: u32 = 512;

/// A soma e a contagem dos pixels de um bloco.
#[derive(Debug, Clone, Copy, Default)]
struct Block {
    rgb: [u64; 3],
    count: u64,
}

impl Block {
    fn add(&mut self, rgba: [u8; 4]) {
        for (sum, channel) in self.rgb.iter_mut().zip(rgba) {
            *sum += u64::from(channel);
        }
        self.count += 1;
    }

    fn average(self) -> [u8; 3] {
        let count = self.count.max(1);
        self.rgb
            .map(|sum| u8::try_from((sum + count / 2) / count).unwrap_or(u8::MAX))
    }
}

/// Os blocos do destino, preenchidos enquanto a imagem `full` é desenhada.
struct Blocks {
    full: ImageSize,
    size: ImageSize,
    cells: Vec<Block>,
}

impl Blocks {
    fn new(full: ImageSize, size: ImageSize) -> Result<Self, ExportError> {
        let pixels = u64::from(size.width) * u64::from(size.height);
        let refused = ExportError::OutOfMemory {
            bytes: size.memory_bytes(),
        };
        let Ok(length) = usize::try_from(pixels) else {
            return Err(refused);
        };
        let mut blocks = Vec::new();
        if blocks.try_reserve_exact(length).is_err() {
            return Err(refused);
        }
        blocks.resize(length, Block::default());
        Ok(Self {
            full,
            size,
            cells: blocks,
        })
    }

    /// Soma no destino os pixels do ladrilho desenhado em `rect`.
    fn add(&mut self, rect: TileRect, rgba: &[u8]) {
        let places =
            (0..rect.height).flat_map(|y| (0..rect.width).map(move |x| (rect.x + x, rect.y + y)));
        for ((x, y), pixel) in places.zip(rgba.as_chunks::<4>().0) {
            if let Some(block) = self.block_of(x, y) {
                block.add(*pixel);
            }
        }
    }

    /// O bloco que recebe o pixel (`x`, `y`) da imagem grande.
    fn block_of(&mut self, x: u32, y: u32) -> Option<&mut Block> {
        let column = u64::from(x) * u64::from(self.size.width) / u64::from(self.full.width);
        let row = u64::from(y) * u64::from(self.size.height) / u64::from(self.full.height);
        let index = usize::try_from(row * u64::from(self.size.width) + column).ok()?;
        self.cells.get_mut(index)
    }

    fn finish(self) -> Result<Picture, ExportError> {
        let mut rgb = reserved(self.size)?;
        rgb.extend(self.cells.into_iter().flat_map(Block::average));
        Ok(Picture {
            size: self.size,
            rgb,
        })
    }
}

/// Desenha `view`, de tamanho `full`, direto numa imagem de tamanho `size`: a
/// grande nunca existe inteira na memória.
pub(super) fn reduced(
    view: &RenderView<'_>,
    assets: &mut AssetCache<'_>,
    full: ImageSize,
    size: ImageSize,
) -> Result<Picture, ExportError> {
    let mut blocks = Blocks::new(full, size)?;
    for rect in tiles(full) {
        blocks.add(rect, render_tile(view, assets, rect)?.rgba());
    }
    blocks.finish()
}

fn tiles(full: ImageSize) -> impl Iterator<Item = TileRect> {
    let step = |side: u32| (0..side.div_ceil(TILE_SIDE)).map(|tile| tile * TILE_SIDE);
    step(full.height).flat_map(move |y| {
        step(full.width).map(move |x| TileRect {
            x,
            y,
            width: TILE_SIDE.min(full.width - x),
            height: TILE_SIDE.min(full.height - y),
        })
    })
}
