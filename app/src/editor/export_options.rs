//! O que o diálogo de exportar escolhe, sem UI: o formulário montado do mapa
//! e da memória da sessão, o resumo do que vai sair e as opções que o core
//! recebe. A conta de área, pixels e limites é toda de `daidalos_core::export`.

mod lorkarium;

use crate::editor::map_editing::LayerKind;
use daidalos_core::document::{ExportArea, Layer, LayerId, MapDocument};
use daidalos_core::export::{
    AreaChoice, ExportOptions, ImageFormat, ImageSize, Quality, RegionError, SizeVerdict,
    export_region, master_image_size,
};
use daidalos_core::geometry::PixelsPerCell;
use thiserror::Error;

pub use lorkarium::LorkariumRefusal;

/// Os pixels por célula que o diálogo oferece prontos; o resto vai em "outro".
pub const PIXEL_PRESETS: [u16; 5] = [50, 70, 100, 140, 200];

/// O formato marcado no diálogo, sem a qualidade.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FormatChoice {
    /// PNG, o padrão.
    #[default]
    Png,
    /// JPG.
    Jpeg,
    /// WebP, com perdas ou sem.
    Webp,
    /// O arquivo `.lkmap`, que o Lorkarium importa.
    Lorkarium,
}

/// As escolhas lembradas enquanto o app está aberto. Camadas, área e grid não
/// entram: saem sempre do mapa.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::export_options::{ExportMemory, FormatChoice};
///
/// let memory = ExportMemory::default();
/// assert_eq!(memory.format, FormatChoice::Png);
/// assert_eq!(memory.pixels_per_cell.get(), 70.0);
/// assert!(memory.lighting);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExportMemory {
    /// PNG, JPG, WebP ou Lorkarium.
    pub format: FormatChoice,
    /// Qualidade do JPG e do WebP com perdas.
    pub quality: Quality,
    /// WebP sem perdas.
    pub lossless: bool,
    /// Resolução da imagem.
    pub pixels_per_cell: PixelsPerCell,
    /// Se a escuridão e as luzes saem na imagem.
    pub lighting: bool,
}

impl Default for ExportMemory {
    fn default() -> Self {
        Self {
            format: FormatChoice::Png,
            quality: Quality::DEFAULT,
            lossless: false,
            pixels_per_cell: PixelsPerCell::DEFAULT,
            lighting: true,
        }
    }
}

impl ExportMemory {
    /// A memória depois de exportar com `options`. O que o formato escolhido
    /// não usa (a qualidade no PNG, "sem perdas" fora do WebP) fica como estava.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::export_options::{ExportMemory, FormatChoice};
    /// use daidalos_core::export::{AreaChoice, ExportOptions, ImageFormat};
    /// use daidalos_core::geometry::PixelsPerCell;
    ///
    /// let options = ExportOptions {
    ///     format: ImageFormat::WebpLossless,
    ///     pixels_per_cell: PixelsPerCell::DEFAULT,
    ///     layers: Vec::new(),
    ///     grid: false,
    ///     lighting: true,
    ///     token_layers: Vec::new(),
    ///     area: AreaChoice::Content,
    /// };
    /// let memory = ExportMemory::default().remember(&options);
    /// assert_eq!(memory.format, FormatChoice::Webp);
    /// assert!(memory.lossless);
    /// ```
    #[must_use]
    pub fn remember(self, options: &ExportOptions) -> Self {
        let (format, quality, lossless) = match options.format {
            ImageFormat::Png => (FormatChoice::Png, self.quality, self.lossless),
            ImageFormat::Jpeg { quality } => (FormatChoice::Jpeg, quality, self.lossless),
            ImageFormat::Webp { quality } => (FormatChoice::Webp, quality, false),
            ImageFormat::WebpLossless => (FormatChoice::Webp, self.quality, true),
        };
        Self {
            format,
            quality,
            lossless,
            pixels_per_cell: options.pixels_per_cell,
            lighting: options.lighting,
        }
    }

    /// A memória depois de exportar um `.lkmap`: o formato e os pixels pedidos;
    /// o que só a imagem usa fica como estava.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::export_options::{ExportMemory, FormatChoice};
    /// use daidalos_core::export::{AreaChoice, ExportOptions, ImageFormat};
    /// use daidalos_core::geometry::PixelsPerCell;
    ///
    /// let options = ExportOptions {
    ///     format: ImageFormat::Png,
    ///     pixels_per_cell: PixelsPerCell::DEFAULT,
    ///     layers: Vec::new(),
    ///     grid: true,
    ///     lighting: false,
    ///     token_layers: Vec::new(),
    ///     area: AreaChoice::Content,
    /// };
    /// let memory = ExportMemory::default().remember_lorkarium(&options);
    /// assert_eq!(memory.format, FormatChoice::Lorkarium);
    /// assert!(memory.lighting);
    /// ```
    #[must_use]
    pub fn remember_lorkarium(self, options: &ExportOptions) -> Self {
        Self {
            format: FormatChoice::Lorkarium,
            pixels_per_cell: options.pixels_per_cell,
            ..self
        }
    }

    /// O formato do core para estas escolhas. No Lorkarium o core não o lê: o
    /// fundo do `.lkmap` é sempre WebP.
    fn image_format(self) -> ImageFormat {
        let quality = self.quality;
        match self.format {
            FormatChoice::Png | FormatChoice::Lorkarium => ImageFormat::Png,
            FormatChoice::Jpeg => ImageFormat::Jpeg { quality },
            FormatChoice::Webp if self.lossless => ImageFormat::WebpLossless,
            FormatChoice::Webp => ImageFormat::Webp { quality },
        }
    }
}

/// O texto de "outro" que não é um número inteiro de 10 a 400.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("pixels per cell must be a whole number in 10..=400, got {value:?}")]
pub struct PixelsRefused {
    /// O que foi digitado.
    pub value: String,
}

/// O que vai sair com as escolhas de agora.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExportSummary {
    /// As células exportadas.
    pub area: ExportArea,
    /// A imagem em pixels.
    pub size: ImageSize,
    /// Se cabe, se é grande ou se passa do limite do formato.
    pub verdict: SizeVerdict,
    /// Se a imagem sai com a coluna da legenda das notas.
    pub legend: bool,
}

/// Por que não há resumo.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum ExportRefusal {
    /// "outro" fora da faixa.
    #[error(transparent)]
    Pixels(#[from] PixelsRefused),
    /// Não há região para exportar.
    #[error(transparent)]
    Region(#[from] RegionError),
}

/// O diálogo preenchido: as escolhas, o campo "outro", as camadas e a área.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::export_options::{ExportForm, ExportMemory};
/// use daidalos_core::document::{DocumentName, MapDocument};
///
/// let map = MapDocument::new(DocumentName::new("Cripta")?);
/// let form = ExportForm::new(&map, ExportMemory::default());
/// // O mapa novo está vazio: não há o que exportar.
/// assert!(form.options(&map).is_none());
/// # Ok::<(), daidalos_core::document::DocumentNameError>(())
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct ExportForm {
    /// Formato, qualidade, sem perdas, pixels prontos e iluminação.
    pub choices: ExportMemory,
    custom_pixels: String,
    layers: Vec<LayerId>,
    area: AreaChoice,
    grid: bool,
    master: bool,
    /// Camadas cujos objetos viram token no `.lkmap`.
    tokens: Vec<LayerId>,
}

impl ExportForm {
    /// Camadas visíveis marcadas (as de Notas nunca); a área marcada do mapa, se houver, já
    /// escolhida; o grid como o mapa o mostra.
    #[must_use]
    pub fn new(map: &MapDocument, memory: ExportMemory) -> Self {
        let visible = map
            .layers()
            .iter()
            .filter(|layer| layer.visible() && offers_in_export(layer));
        let custom_pixels = match preset_of(memory.pixels_per_cell) {
            Some(_) => String::new(),
            None => memory.pixels_per_cell.get().to_string(),
        };
        let area = map
            .export_area()
            .map_or(AreaChoice::Content, |_| AreaChoice::Marked);
        Self {
            choices: memory,
            custom_pixels,
            layers: visible.map(Layer::id).collect(),
            tokens: Vec::new(),
            area,
            grid: map.grid().visible,
            master: false,
        }
    }

    /// Se o grid sai na imagem. Nunca vem da memória: cada diálogo segue o
    /// mapa.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::export_options::{ExportForm, ExportMemory};
    /// use daidalos_core::document::{DocumentName, MapDocument};
    ///
    /// let map = MapDocument::new(DocumentName::new("Cripta")?);
    /// let form = ExportForm::new(&map, ExportMemory::default());
    /// assert_eq!(form.grid(), map.grid().visible);
    /// # Ok::<(), daidalos_core::document::DocumentNameError>(())
    /// ```
    #[must_use]
    pub fn grid(&self) -> bool {
        self.grid
    }

    /// Marca ou desmarca "Grid" só para esta imagem; o mapa não muda.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::editor::export_options::{ExportForm, ExportMemory};
    /// use daidalos_core::document::{DocumentName, MapDocument};
    ///
    /// let map = MapDocument::new(DocumentName::new("Cripta")?);
    /// let mut form = ExportForm::new(&map, ExportMemory::default());
    /// form.set_grid(false);
    /// assert!(!form.grid() && map.grid().visible);
    /// # Ok::<(), daidalos_core::document::DocumentNameError>(())
    /// ```
    pub fn set_grid(&mut self, grid: bool) {
        self.grid = grid;
    }

    /// Se sai a imagem do mestre. Nunca vem da memória: cada diálogo começa sem.
    #[must_use]
    pub fn master(&self) -> bool {
        self.master
    }

    /// Marca ou desmarca "Imagem do mestre".
    pub fn set_master(&mut self, master: bool) {
        self.master = master;
    }

    /// O texto do campo "outro".
    #[must_use]
    pub fn custom_pixels(&self) -> &str {
        &self.custom_pixels
    }

    /// O valor pronto marcado: nenhum enquanto "outro" tem texto.
    #[must_use]
    pub fn chosen_preset(&self) -> Option<u16> {
        if !self.custom_pixels.is_empty() {
            return None;
        }
        preset_of(self.choices.pixels_per_cell)
    }

    /// Marca um valor pronto e esvazia "outro".
    pub fn choose_preset(&mut self, preset: u16) {
        self.choices.pixels_per_cell = PixelsPerCell::clamped(f32::from(preset));
        self.custom_pixels.clear();
    }

    /// Digita em "outro". Esvaziado, volta a um valor pronto.
    pub fn type_pixels(&mut self, text: &str) {
        text.clone_into(&mut self.custom_pixels);
        if text.is_empty() && preset_of(self.choices.pixels_per_cell).is_none() {
            self.choices.pixels_per_cell = PixelsPerCell::DEFAULT;
        }
    }

    /// Os pixels por célula valendo: o de "outro", se tiver texto.
    ///
    /// # Errors
    ///
    /// [`PixelsRefused`] quando "outro" não é um inteiro de 10 a 400.
    pub fn pixels_per_cell(&self) -> Result<PixelsPerCell, PixelsRefused> {
        if self.custom_pixels.is_empty() {
            return Ok(self.choices.pixels_per_cell);
        }
        let typed = self.custom_pixels.trim().parse::<u16>().ok();
        typed
            .and_then(|value| PixelsPerCell::new(f32::from(value)).ok())
            .ok_or_else(|| PixelsRefused {
                value: self.custom_pixels.clone(),
            })
    }

    /// Se a camada entra na imagem.
    #[must_use]
    pub fn includes(&self, layer: LayerId) -> bool {
        self.layers.contains(&layer)
    }

    /// Marca ou desmarca a camada.
    pub fn set_layer(&mut self, layer: LayerId, included: bool) {
        self.layers.retain(|&chosen| chosen != layer);
        if included {
            self.layers.push(layer);
        }
    }

    /// A área valendo: sem área no mapa, é sempre o conteúdo.
    #[must_use]
    pub fn area(&self, map: &MapDocument) -> AreaChoice {
        match map.export_area() {
            Some(_) => self.area,
            None => AreaChoice::Content,
        }
    }

    /// A última escolha de área, ainda que o mapa já não tenha uma marcada.
    #[must_use]
    pub fn chosen_area(&self) -> AreaChoice {
        self.area
    }

    /// Escolhe entre o conteúdo e a área marcada.
    pub fn set_area(&mut self, area: AreaChoice) {
        self.area = area;
    }

    /// A região, o tamanho da imagem e o veredito, pelas regras do core.
    ///
    /// # Errors
    ///
    /// [`ExportRefusal`] quando "outro" está fora da faixa ou não há região.
    pub fn summary(&self, map: &MapDocument) -> Result<ExportSummary, ExportRefusal> {
        let pixels_per_cell = self.pixels_per_cell()?;
        let options = self.core_options(map, pixels_per_cell);
        let area = export_region(map, &options)?;
        let bare = ImageSize::of(area, pixels_per_cell);
        // Sem camada de Notas é o próprio `bare`; com a região achada, não falha.
        let size = master_image_size(map, &options).unwrap_or(bare);
        Ok(ExportSummary {
            area,
            size,
            verdict: size.verdict(self.choices.image_format()),
            legend: size != bare,
        })
    }

    /// O que entregar ao core; `None` enquanto não dá para exportar.
    #[must_use]
    pub fn options(&self, map: &MapDocument) -> Option<ExportOptions> {
        if !self.can_export(map) {
            return None;
        }
        let pixels_per_cell = self.pixels_per_cell().ok()?;
        Some(self.core_options(map, pixels_per_cell))
    }

    /// Se o formato marcado consegue sair: cada um com os seus limites.
    fn can_export(&self, map: &MapDocument) -> bool {
        if self.choices.format == FormatChoice::Lorkarium {
            return self.lorkarium_summary(map).is_ok();
        }
        let summary = self.summary(map);
        summary.is_ok_and(|ready| !matches!(ready.verdict, SizeVerdict::OverFormat { .. }))
    }

    fn core_options(&self, map: &MapDocument, pixels_per_cell: PixelsPerCell) -> ExportOptions {
        let mut layers = self.layers.clone();
        // O `.lkmap` é o mapa dos jogadores: as notas não entram.
        if self.master && self.choices.format != FormatChoice::Lorkarium {
            layers.extend(visible_notes_layers(map).map(Layer::id));
        }
        ExportOptions {
            format: self.choices.image_format(),
            pixels_per_cell,
            layers,
            grid: self.grid,
            lighting: self.choices.lighting,
            token_layers: self.token_layers(),
            area: self.area(map),
        }
    }
}

/// O valor pronto igual a `pixels_per_cell`, se houver.
fn preset_of(pixels_per_cell: PixelsPerCell) -> Option<u16> {
    PIXEL_PRESETS
        .into_iter()
        .find(|&preset| f32::from(preset).total_cmp(&pixels_per_cell.get()).is_eq())
}

#[cfg(test)]
pub(crate) mod fixtures;

/// Se o diálogo oferece a camada: as de Notas são do mestre e não entram na
/// imagem dos jogadores.
pub(crate) fn offers_in_export(layer: &Layer) -> bool {
    LayerKind::of(layer) != LayerKind::Notes
}

/// Quantas notas há em camadas de Notas visíveis; sem nenhuma, o diálogo não
/// oferece a imagem do mestre.
pub(crate) fn visible_note_count(map: &MapDocument) -> usize {
    visible_notes_layers(map)
        .map(|layer| layer.notes().len())
        .sum()
}

/// Se o pedido é da imagem do mestre: só ela leva uma camada de Notas em
/// `options.layers`.
pub(crate) fn is_master_image(map: &MapDocument, options: &ExportOptions) -> bool {
    map.layers()
        .iter()
        .any(|layer| !offers_in_export(layer) && options.layers.contains(&layer.id()))
}

fn visible_notes_layers(map: &MapDocument) -> impl Iterator<Item = &Layer> {
    map.layers()
        .iter()
        .filter(|layer| layer.visible() && !offers_in_export(layer))
}

#[cfg(test)]
mod tests;
