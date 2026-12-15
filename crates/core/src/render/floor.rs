//! Um item do Chão no ladrilho, pelas regras do viewport: preenchimento por
//! par-ímpar e contorno nas formas, linha de pontas redondas no pincel, um
//! caminho só nas células, borda suave no traço e a borracha como recorte do
//! próprio item.

use tiny_skia::{FillRule, Path, Pixmap};

use super::assets::AssetCache;
use super::blur::reach;
use super::canvas::{PixelRect, Projection, over, whole};
use super::mask::Coverage;
use super::paint::Ink;
use super::path::{MITER_LIMIT, brush_outline, cells_path, outline_of, shape_path};
use crate::document::{AreaFill, BrushPath, FloorGeometry, Paint};

/// Espessura mínima do contorno: a mesma da tela.
const MIN_OUTLINE_PX: f32 = 0.5;

/// Uma parte do item: a tinta e o quanto ela cobre cada pixel.
type Part = (Ink, Coverage);

/// Pinta os itens de uma camada no grupo dela, que tem o tamanho do ladrilho.
pub(super) struct FloorPainter<'a, 'b> {
    pub(super) projection: Projection,
    pub(super) region: PixelRect,
    pub(super) assets: &'a mut AssetCache<'b>,
    pub(super) group: &'a mut Pixmap,
}

impl FloorPainter<'_, '_> {
    pub(super) fn draw_all(mut self, items: &[AreaFill]) {
        for item in items {
            self.draw(item);
        }
    }

    fn draw(&mut self, item: &AreaFill) {
        let Some(rect) = self.touched(item) else {
            return;
        };
        let parts = self.parts(item, rect);
        if parts.is_empty() {
            return;
        }
        let mut kept = Coverage::full(rect);
        for cut in item.erasures() {
            kept.cut(&self.stroked(cut, rect));
        }
        self.blend(rect, &parts, &kept);
    }

    /// Os pixels do ladrilho que o item pode pintar.
    fn touched(&self, item: &AreaFill) -> Option<PixelRect> {
        let outline = item.stroke().map_or(0.0, |stroke| stroke.width.get());
        let miter = outline * self.projection.zoom() * MITER_LIMIT / 2.0;
        let soft = match item.geometry() {
            FloorGeometry::Brush(path) => reach(self.deviation(path)),
            FloorGeometry::Shape(_) | FloorGeometry::Cells(_) => 0,
        };
        let margin = soft.max(whole(miter.max(MIN_OUTLINE_PX).ceil()));
        let drawn = self.projection.rect(item.bounds()).grown(margin);
        drawn.intersect(self.region)
    }

    /// Na ordem em que se pintam. Pincel e células não têm contorno.
    fn parts(&mut self, item: &AreaFill, rect: PixelRect) -> Vec<Part> {
        let fill = item.fill();
        match item.geometry() {
            FloorGeometry::Shape(shape) => {
                let path = shape_path(shape, self.projection);
                self.shape_parts(item, path, rect)
            }
            FloorGeometry::Brush(path) => fill
                .map(|paint| (self.ink(paint), self.stroked(path, rect)))
                .into_iter()
                .collect(),
            FloorGeometry::Cells(set) => fill
                .zip(cells_path(set.cells(), self.projection))
                .map(|(paint, path)| {
                    let coverage = Coverage::of(&path, FillRule::Winding, rect);
                    (self.ink(paint), coverage)
                })
                .into_iter()
                .collect(),
        }
    }

    fn shape_parts(&mut self, item: &AreaFill, path: Option<Path>, rect: PixelRect) -> Vec<Part> {
        let Some(path) = path else {
            return Vec::new();
        };
        let mut parts = Vec::new();
        if let Some(paint) = item.fill() {
            let coverage = Coverage::of(&path, FillRule::EvenOdd, rect);
            parts.push((self.ink(paint), coverage));
        }
        if let Some(stroke) = item.stroke() {
            let width = (stroke.width.get() * self.projection.zoom()).max(MIN_OUTLINE_PX);
            if let Some(outline) = outline_of(&path, width) {
                let coverage = Coverage::of(&outline, FillRule::Winding, rect);
                parts.push((self.ink(&stroke.paint), coverage));
            }
        }
        parts
    }

    fn ink(&mut self, paint: &Paint) -> Ink {
        Ink::of(paint, self.assets, self.projection)
    }

    fn deviation(&self, path: &BrushPath) -> f32 {
        path.softness().edge(path.width()).deviation * self.projection.zoom()
    }

    /// A silhueta de um traço de pincel (ou de borracha): o miolo, borrado.
    fn stroked(&self, path: &BrushPath, rect: PixelRect) -> Coverage {
        let width = path.softness().edge(path.width()).core_width * self.projection.zoom();
        match brush_outline(path.points(), width, self.projection) {
            Some(outline) => Coverage::blurred(&outline, rect, self.deviation(path)),
            None => Coverage::empty(rect),
        }
    }

    /// Junta as partes do item, recorta o conjunto e o põe sobre o grupo.
    fn blend(&mut self, rect: PixelRect, parts: &[Part], kept: &Coverage) {
        let region = self.region;
        let pixels = self.group.data_mut().as_chunks_mut::<4>().0;
        for (x, y) in rect.pixels() {
            let item =
                parts
                    .iter()
                    .fold([0; 4], |below, (ink, coverage)| match coverage.at(x, y) {
                        0 => below,
                        alpha => over(below, ink.at(x, y), alpha),
                    });
            if item[3] > 0 {
                let at = region.index_of(x, y);
                pixels[at] = over(pixels[at], item, kept.at(x, y));
            }
        }
    }
}
