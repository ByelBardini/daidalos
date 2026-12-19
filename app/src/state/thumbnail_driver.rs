//! Desenha as miniaturas que faltam ou envelheceram, uma por vez: lê o cache,
//! pega o documento, carrega as imagens na thread da interface, desenha e grava
//! fora dela e publica no `Signal<Thumbnails>`.

use std::sync::Arc;

use daidalos_api::library::MapId;
use daidalos_api::maps::MapSummary;
use daidalos_core::document::{Layer, MapDocument};
use daidalos_core::export::{AreaChoice, ExportError, PreviewRequest, RegionError, render_preview};
use dioxus::prelude::{ReadableExt, Signal, WritableExt};
use tokio::sync::{Mutex, Notify, oneshot};

use super::export_job::ExportExecutor;
use super::thumbnails::{ThumbnailJob, Thumbnails, data_uri};
use crate::editor::export_options::offers_in_export;
use crate::services::{
    LibraryFailure, LibraryRepository, ObjectStore, PackRenderAssets, TextureStore, ThumbnailStore,
};

/// Maior lado da miniatura, em pixels.
const THUMBNAIL_SIDE: u16 = 400;

/// O I/O de que as miniaturas precisam, cada um atrás da sua porta.
#[derive(Clone)]
pub struct ThumbnailPorts {
    /// De onde vêm os documentos.
    pub repository: Arc<dyn LibraryRepository>,
    /// O cache das miniaturas.
    pub store: Arc<dyn ThumbnailStore>,
    /// As texturas importadas.
    pub textures: Arc<dyn TextureStore>,
    /// Os objetos importados.
    pub objects: Arc<dyn ObjectStore>,
    /// Onde o desenho roda.
    pub executor: Arc<dyn ExportExecutor>,
}

/// Como terminou um desenho.
enum Outcome {
    Drawn {
        doc_version: u64,
        png: Vec<u8>,
    },
    /// O mapa não tem o que mostrar.
    Empty,
    Failed,
    /// O mapa não está mais lá.
    Gone,
}

/// Tudo o que o desenho leva para a outra thread.
struct Drawing {
    map: MapId,
    doc_version: u64,
    document: MapDocument,
    assets: PackRenderAssets,
    store: Arc<dyn ThumbnailStore>,
}

/// Dono das miniaturas enquanto a biblioteca vive. Clonar divide o mesmo estado.
///
/// # Examples
///
/// ```no_run
/// use daidalos_api::maps::MapSummary;
/// use daidalos_app::state::ThumbnailDriver;
///
/// async fn draw(driver: ThumbnailDriver, maps: Vec<MapSummary>) {
///     driver.request(&maps);
///     driver.run().await;
/// }
/// ```
#[derive(Clone)]
pub struct ThumbnailDriver {
    ports: ThumbnailPorts,
    thumbnails: Signal<Thumbnails>,
    wake: Arc<Notify>,
    turn: Arc<Mutex<()>>,
}

impl PartialEq for ThumbnailDriver {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.turn, &other.turn)
    }
}

impl ThumbnailDriver {
    /// Liga as portas ao estado.
    ///
    /// # Examples
    ///
    /// Ver [`ThumbnailDriver`].
    #[must_use]
    pub fn new(ports: ThumbnailPorts, thumbnails: Signal<Thumbnails>) -> Self {
        Self {
            ports,
            thumbnails,
            wake: Arc::default(),
            turn: Arc::default(),
        }
    }

    /// Publica o que o cache já tem e enfileira quem não tem a versão atual.
    ///
    /// # Examples
    ///
    /// Ver [`ThumbnailDriver`].
    pub fn request(&self, maps: &[MapSummary]) {
        for map in maps {
            self.ask(&map.id, map.doc_version);
        }
    }

    /// A última miniatura conhecida do mapa, sem gerar nem mexer no estado
    /// (para quem só lê, como a lixeira).
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use daidalos_api::library::MapId;
    /// use daidalos_app::state::ThumbnailDriver;
    ///
    /// fn trashed(driver: &ThumbnailDriver) -> Option<String> {
    ///     driver.cached(&MapId::new("m-1"))
    /// }
    /// ```
    #[must_use]
    pub fn cached(&self, map: &MapId) -> Option<String> {
        if let Some(shown) = self.thumbnails.peek().image(map) {
            return Some(shown.to_owned());
        }
        self.stored(map).map(|(_, png)| data_uri(&png))
    }

    /// Desenha o que for pedido, um mapa por vez. Não termina; com um laço já
    /// rodando, volta na hora. Precisa de uma tarefa que viva com a biblioteca.
    ///
    /// # Examples
    ///
    /// Ver [`ThumbnailDriver`].
    pub async fn run(&self) {
        let Ok(_only) = self.turn.try_lock() else {
            return;
        };
        loop {
            match self.start_next() {
                Some(job) => self.work_on(job).await,
                None => self.wake.notified().await,
            }
        }
    }

    fn ask(&self, map: &MapId, doc_version: u64) {
        if !self.thumbnails.peek().wants(map, doc_version) {
            return;
        }
        self.show_stored(map);
        if !self.thumbnails.peek().wants(map, doc_version) {
            return;
        }
        self.edit(|thumbnails| thumbnails.enqueue(map.clone(), doc_version));
        self.wake.notify_one();
    }

    /// Sem imagem na tela, mostra a guardada, mesmo que seja de outra versão.
    fn show_stored(&self, map: &MapId) {
        if self.thumbnails.peek().image(map).is_some() {
            return;
        }
        if let Some((doc_version, png)) = self.stored(map) {
            self.edit(|thumbnails| thumbnails.show(map.clone(), doc_version, &png));
        }
    }

    fn stored(&self, map: &MapId) -> Option<(u64, Vec<u8>)> {
        self.ports.store.latest(map).unwrap_or_else(|error| {
            tracing::warn!(%error, map = map.as_str(), "thumbnail cache was not read");
            None
        })
    }

    fn start_next(&self) -> Option<ThumbnailJob> {
        if !self.thumbnails.peek().has_queued() {
            return None;
        }
        let mut thumbnails = self.thumbnails;
        thumbnails.write().start_next()
    }

    async fn work_on(&self, job: ThumbnailJob) {
        let outcome = self.draw(&job.map).await;
        self.edit(|thumbnails| conclude(thumbnails, job, outcome));
    }

    /// O documento vem da porta e as imagens são lidas aqui: as portas de
    /// textura e de objeto não saem da thread da interface.
    async fn draw(&self, map: &MapId) -> Outcome {
        let response = match self.ports.repository.get_map(map).await {
            Ok(response) => response,
            Err(LibraryFailure::NotFound) => return Outcome::Gone,
            Err(failure) => return unread(map, failure),
        };
        let textures = self.ports.textures.as_ref();
        let objects = self.ports.objects.as_ref();
        let drawing = Drawing {
            map: map.clone(),
            doc_version: response.summary.doc_version,
            assets: PackRenderAssets::load(&response.document, textures, objects),
            document: response.document,
            store: Arc::clone(&self.ports.store),
        };
        self.hand_over(drawing).await
    }

    async fn hand_over(&self, drawing: Drawing) -> Outcome {
        let map = drawing.map.clone();
        let (sender, drawn) = oneshot::channel();
        self.ports.executor.run(Box::new(move || {
            // Sem quem ouça (a biblioteca fechou) não há o que avisar.
            let _ = sender.send(drawing.run());
        }));
        drawn.await.unwrap_or_else(|_| abandoned(&map))
    }

    fn edit(&self, change: impl FnOnce(&mut Thumbnails)) {
        let mut thumbnails = self.thumbnails;
        change(&mut thumbnails.write());
    }
}

impl Drawing {
    fn run(self) -> Outcome {
        let request = preview_request(&self.document);
        let png = match render_preview(&self.document, &request, &self.assets) {
            Ok(preview) => preview.png,
            Err(ExportError::Region(RegionError::Empty)) => return Outcome::Empty,
            Err(error) => return undrawn(&self.map, &error),
        };
        self.save(&png);
        Outcome::Drawn {
            doc_version: self.doc_version,
            png,
        }
    }

    /// Sem gravar, a imagem ainda vale para esta execução.
    fn save(&self, png: &[u8]) {
        if let Err(error) = self.store.save(&self.map, self.doc_version, png) {
            tracing::warn!(%error, map = self.map.as_str(), "thumbnail was not saved");
        }
    }
}

fn conclude(thumbnails: &mut Thumbnails, job: ThumbnailJob, outcome: Outcome) {
    thumbnails.finish();
    match outcome {
        Outcome::Drawn { doc_version, png } => thumbnails.show(job.map, doc_version, &png),
        Outcome::Empty => {
            thumbnails.hide(&job.map);
            thumbnails.give_up(job);
        }
        Outcome::Failed => thumbnails.give_up(job),
        Outcome::Gone => {}
    }
}

/// A imagem do cartão é a que o mapa daria na exportação: camadas visíveis que
/// não são de Notas, o grid como o mapa o mostra, a luz e a área marcada.
fn preview_request(map: &MapDocument) -> PreviewRequest {
    let layers = map.layers().iter();
    let drawn = layers.filter(|layer| layer.visible() && offers_in_export(layer));
    let area = map
        .export_area()
        .map_or(AreaChoice::Content, |_| AreaChoice::Marked);
    PreviewRequest {
        layers: drawn.map(Layer::id).collect(),
        grid: map.grid().visible,
        lighting: true,
        area,
        max_side: THUMBNAIL_SIDE,
    }
}

fn unread(map: &MapId, failure: LibraryFailure) -> Outcome {
    tracing::warn!(%failure, map = map.as_str(), "map was not read for its thumbnail");
    Outcome::Failed
}

fn undrawn(map: &MapId, error: &ExportError) -> Outcome {
    tracing::warn!(%error, map = map.as_str(), "thumbnail was not drawn");
    Outcome::Failed
}

fn abandoned(map: &MapId) -> Outcome {
    tracing::warn!(
        map = map.as_str(),
        "thumbnail worker ended without an answer"
    );
    Outcome::Failed
}

#[cfg(test)]
mod tests;
