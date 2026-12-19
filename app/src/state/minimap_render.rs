//! Desenha a imagem do minimapa: espera o documento parar de mudar, lê as
//! imagens na thread da interface, desenha no executor e publica no `Signal`.

use std::sync::Arc;
use std::time::Duration;

use daidalos_core::document::{ExportArea, Layer, MapDocument};
use daidalos_core::export::{
    AreaChoice, ExportError, Preview, PreviewRequest, RegionError, render_preview,
};
use dioxus::prelude::{ReadableExt, Signal, WritableExt};
use tokio::sync::{Notify, oneshot};

use super::export_job::ExportExecutor;
use super::thumbnails::data_uri;
use crate::editor::export_options::offers_in_export;
use crate::editor::map_editing::MapEditing;
use crate::services::{ObjectStore, PackRenderAssets, TextureStore};

/// Quanto o documento precisa ficar parado antes do desenho.
const SETTLE_DELAY: Duration = Duration::from_secs(1);

/// Maior lado da imagem, em pixels.
const MINIMAP_SIDE: u16 = 400;

/// A imagem do mapa e a área do mundo que ela cobre.
///
/// # Examples
///
/// ```
/// use daidalos_app::state::MinimapImage;
/// use daidalos_core::document::ExportArea;
/// use daidalos_core::geometry::CellCoord;
///
/// let area = ExportArea::new(CellCoord::new(0, 0), 4, 3)?;
/// let image = MinimapImage { uri: "data:image/png;base64,".to_owned(), area };
/// assert_eq!(image.area.bounds().width(), 4.0);
/// # Ok::<(), daidalos_core::document::ExportAreaError>(())
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct MinimapImage {
    /// A imagem como `data:` PNG.
    pub uri: String,
    /// Onde ela fica no mundo.
    pub area: ExportArea,
}

/// O I/O de que o minimapa precisa, cada um atrás da sua porta.
#[derive(Clone)]
pub struct MinimapPorts {
    /// As texturas importadas.
    pub textures: Arc<dyn TextureStore>,
    /// Os objetos importados.
    pub objects: Arc<dyn ObjectStore>,
    /// Onde o desenho roda.
    pub executor: Arc<dyn ExportExecutor>,
}

/// Como terminou um desenho.
enum Outcome {
    Drawn(MinimapImage),
    /// O mapa não tem o que mostrar.
    Empty,
    /// Falhou: a imagem anterior continua.
    Failed,
}

/// Dono da imagem do minimapa de um mapa aberto. Clonar divide o mesmo estado:
/// a tela chama [`MinimapRender::edited`] a cada revisão nova enquanto
/// [`MinimapRender::run`] roda numa tarefa.
///
/// # Examples
///
/// ```no_run
/// use daidalos_app::state::MinimapRender;
///
/// async fn keep_drawing(render: MinimapRender) {
///     render.run().await;
/// }
/// ```
#[derive(Clone)]
pub struct MinimapRender {
    ports: MinimapPorts,
    editing: Signal<Option<MapEditing>>,
    image: Signal<Option<MinimapImage>>,
    wake: Arc<Notify>,
}

impl PartialEq for MinimapRender {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.wake, &other.wake)
    }
}

impl MinimapRender {
    /// Liga as portas ao documento em edição e à imagem publicada.
    ///
    /// # Examples
    ///
    /// Ver [`MinimapRender`].
    #[must_use]
    pub fn new(
        ports: MinimapPorts,
        editing: Signal<Option<MapEditing>>,
        image: Signal<Option<MinimapImage>>,
    ) -> Self {
        Self {
            ports,
            editing,
            image,
            wake: Arc::default(),
        }
    }

    /// O documento mudou: o prazo de 1 s recomeça.
    ///
    /// # Examples
    ///
    /// Ver [`MinimapRender`].
    pub fn edited(&self) {
        self.wake.notify_one();
    }

    /// Redesenha a cada revisão nova, um desenho por vez. Não termina; a
    /// tarefa morre com a tela.
    ///
    /// # Examples
    ///
    /// Ver [`MinimapRender`].
    pub async fn run(&self) {
        let mut drawn = None;
        loop {
            if self.revision() == drawn {
                self.wake.notified().await;
                continue;
            }
            self.settle().await;
            drawn = self.revision();
            self.redraw().await;
        }
    }

    fn revision(&self) -> Option<u64> {
        self.editing.peek().as_ref().map(MapEditing::revision)
    }

    /// Volta só depois de [`SETTLE_DELAY`] sem aviso de edição.
    async fn settle(&self) {
        while tokio::time::timeout(SETTLE_DELAY, self.wake.notified())
            .await
            .is_ok()
        {}
    }

    async fn redraw(&self) {
        let image = match self.draw().await {
            Outcome::Drawn(image) => Some(image),
            Outcome::Empty => None,
            Outcome::Failed => return,
        };
        let mut shown = self.image;
        shown.set(image);
    }

    /// As imagens são lidas aqui: as portas de textura e de objeto não saem da
    /// thread da interface.
    async fn draw(&self) -> Outcome {
        let Some(document) = self.document() else {
            return Outcome::Empty;
        };
        let textures = self.ports.textures.as_ref();
        let objects = self.ports.objects.as_ref();
        let assets = PackRenderAssets::load(&document, textures, objects);
        let (sender, drawn) = oneshot::channel();
        self.ports.executor.run(Box::new(move || {
            let request = preview_request(&document);
            // Sem quem ouça (o editor fechou) não há o que avisar.
            let _ = sender.send(outcome_of(render_preview(&document, &request, &assets)));
        }));
        drawn.await.unwrap_or_else(|_| abandoned())
    }

    fn document(&self) -> Option<MapDocument> {
        let editing = self.editing.peek();
        editing.as_ref().map(|state| state.document().clone())
    }
}

/// O que está visível e sairia na exportação, sem grid nem notas.
fn preview_request(map: &MapDocument) -> PreviewRequest {
    let layers = map.layers().iter();
    let drawn = layers.filter(|layer| layer.visible() && offers_in_export(layer));
    PreviewRequest {
        layers: drawn.map(Layer::id).collect(),
        grid: false,
        lighting: true,
        area: AreaChoice::Content,
        max_side: MINIMAP_SIDE,
    }
}

fn outcome_of(result: Result<Preview, ExportError>) -> Outcome {
    match result {
        Ok(preview) => Outcome::Drawn(MinimapImage {
            uri: data_uri(&preview.png),
            area: preview.area,
        }),
        Err(ExportError::Region(RegionError::Empty)) => Outcome::Empty,
        Err(error) => undrawn(&error),
    }
}

fn undrawn(error: &ExportError) -> Outcome {
    tracing::warn!(%error, "minimap was not drawn");
    Outcome::Failed
}

fn abandoned() -> Outcome {
    tracing::warn!("minimap worker ended without an answer");
    Outcome::Failed
}

#[cfg(test)]
mod tests;
