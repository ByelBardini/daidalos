//! O que o diálogo de exportar escolhe, sem UI: o formulário montado do mapa
//! e da memória da sessão, o resumo do que vai sair e as opções que o core
//! recebe. A conta de área, pixels e limites é toda de `daidalos_core::export`.

use crate::editor::map_editing::LayerKind;
use daidalos_core::document::{ExportArea, Layer, LayerId, MapDocument};
use daidalos_core::export::{
    AreaChoice, ExportOptions, ImageFormat, ImageSize, Quality, RegionError, SizeVerdict,
    export_region, master_image_size,
};
use daidalos_core::geometry::PixelsPerCell;
use thiserror::Error;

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
    /// PNG, JPG ou WebP.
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

    /// O formato do core para estas escolhas.
    fn image_format(self) -> ImageFormat {
        let quality = self.quality;
        match self.format {
            FormatChoice::Png => ImageFormat::Png,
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
        let summary = self.summary(map).ok()?;
        if matches!(summary.verdict, SizeVerdict::OverFormat { .. }) {
            return None;
        }
        let pixels_per_cell = self.pixels_per_cell().ok()?;
        Some(self.core_options(map, pixels_per_cell))
    }

    fn core_options(&self, map: &MapDocument, pixels_per_cell: PixelsPerCell) -> ExportOptions {
        let mut layers = self.layers.clone();
        if self.master {
            layers.extend(visible_notes_layers(map).map(Layer::id));
        }
        ExportOptions {
            format: self.choices.image_format(),
            pixels_per_cell,
            layers,
            grid: self.grid,
            lighting: self.choices.lighting,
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

/// Mapas dos testes do modelo e do diálogo.
#[cfg(test)]
pub(crate) mod fixtures {
    use std::any::Any;
    use std::rc::Rc;

    use dioxus::core::ElementId;
    use dioxus::html::{
        PlatformEventData, SerializedFormData, SerializedHtmlEventConverter, set_event_converter,
    };
    use dioxus::prelude::{Event, VirtualDom};

    use daidalos_core::commands::{EditCommand, History};
    use daidalos_core::document::{
        AreaFill, Color, DocumentName, LayerId, MapDocument, Note, NoteIcon, NoteId, NoteText,
        Paint, ShapeId,
    };
    use daidalos_core::geometry::{ShapeGeometry, WorldPoint, WorldRect};
    use uuid::Uuid;

    /// Marca uma caixa: o `change` que o `dom_events` da biblioteca não tem.
    pub(crate) fn check_box(dom: &VirtualDom, target: ElementId) {
        set_event_converter(Box::new(SerializedHtmlEventConverter));
        let data = SerializedFormData::new("true".to_owned(), Vec::new());
        let data: Rc<dyn Any> = Rc::new(PlatformEventData::new(Box::new(data)));
        let event = Event::new(data, true);
        dom.runtime().handle_event("change", event, target);
    }

    /// Aplica o comando pelo histórico, como o editor.
    pub(crate) fn run(map: &mut MapDocument, command: EditCommand) {
        History::default()
            .execute(map, command)
            .expect("the command applies");
    }

    /// Um mapa com uma sala de `columns` × `rows` células na origem; com a
    /// borda, o conteúdo tem 2 células a mais em cada lado.
    pub(crate) fn room_map(columns: u16, rows: u16) -> MapDocument {
        let mut map = MapDocument::new(DocumentName::new("Cripta").expect("a valid name"));
        let corner = |x, y| WorldPoint::new(x, y).expect("inside the world");
        let rect = WorldRect::from_corners(
            corner(0.0, 0.0),
            corner(f32::from(columns), f32::from(rows)),
        );
        let shape = AreaFill::new(
            ShapeId::from_uuid(Uuid::from_u128(1)),
            ShapeGeometry::rect(rect).expect("a rectangle with area"),
            Some(Paint::Solid(Color::rgb(0, 0, 0))),
            None,
        );
        let layer = LayerId::FIRST;
        run(&mut map, EditCommand::AddShape { layer, shape });
        map
    }

    /// O mesmo mapa com o grid oculto, como o documento salvo o traria.
    pub(crate) fn hide_grid(map: &MapDocument) -> MapDocument {
        let mut saved = serde_json::to_value(map).expect("a map serializes");
        saved["grid"]["visible"] = false.into();
        serde_json::from_value(saved).expect("a saved map loads")
    }

    /// Põe uma nota com cada texto na camada de Notas do mapa novo.
    pub(crate) fn add_notes(map: &mut MapDocument, texts: &[&str]) {
        let notes = (1u16..).zip(texts).map(|(index, text)| Note {
            id: NoteId::from_uuid(Uuid::from_u128(u128::from(index) + 100)),
            position: WorldPoint::new(f32::from(index), 1.0).expect("inside the world"),
            text: NoteText::new(text).expect("a short text"),
            icon: NoteIcon::default(),
            color: Color::rgb(216, 178, 90),
        });
        let notes = notes.collect();
        let layer = LayerId::FIFTH;
        run(map, EditCommand::AddNotes { layer, notes });
    }
}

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
