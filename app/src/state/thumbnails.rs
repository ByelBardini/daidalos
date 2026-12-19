//! O que se sabe das miniaturas nesta execução: a imagem de cada mapa, a fila do
//! que falta desenhar e o que não adianta tentar de novo. Puro: quem lê o cache
//! e desenha é o `ThumbnailDriver`.

use std::collections::{HashMap, HashSet, VecDeque};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use daidalos_api::library::MapId;

/// Um mapa a desenhar e a versão que se pediu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ThumbnailJob {
    pub(super) map: MapId,
    pub(super) doc_version: u64,
}

#[derive(Debug, Clone, PartialEq)]
struct Picture {
    doc_version: u64,
    data_uri: String,
}

/// As miniaturas que a biblioteca mostra.
///
/// # Examples
///
/// ```
/// use daidalos_api::library::MapId;
/// use daidalos_app::state::Thumbnails;
///
/// let thumbnails = Thumbnails::default();
/// assert_eq!(thumbnails.image(&MapId::new("m-1")), None);
/// ```
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Thumbnails {
    pictures: HashMap<MapId, Picture>,
    queue: VecDeque<ThumbnailJob>,
    drawing: Option<ThumbnailJob>,
    given_up: HashSet<(MapId, u64)>,
}

impl Thumbnails {
    /// A imagem do mapa como `data:` URI; pode ser a de uma versão anterior
    /// enquanto a nova não chega.
    ///
    /// # Examples
    ///
    /// Ver [`Thumbnails`].
    #[must_use]
    pub fn image(&self, map: &MapId) -> Option<&str> {
        let picture = self.pictures.get(map)?;
        Some(&picture.data_uri)
    }

    /// Se há o que fazer pela versão `doc_version`: ela não está pronta, nem na
    /// fila, nem sendo desenhada, nem já deu em nada.
    pub(super) fn wants(&self, map: &MapId, doc_version: u64) -> bool {
        let shown = self.pictures.get(map).map(|picture| picture.doc_version);
        let asked = |job: &ThumbnailJob| job.map == *map && job.doc_version == doc_version;
        shown != Some(doc_version)
            && !self.queue.iter().chain(&self.drawing).any(asked)
            && !self.given_up.contains(&(map.clone(), doc_version))
    }

    pub(super) fn show(&mut self, map: MapId, doc_version: u64, png: &[u8]) {
        let data_uri = data_uri(png);
        let picture = Picture {
            doc_version,
            data_uri,
        };
        self.pictures.insert(map, picture);
    }

    /// Põe na fila; um pedido anterior do mesmo mapa dá lugar a este.
    pub(super) fn enqueue(&mut self, map: MapId, doc_version: u64) {
        match self.queue.iter_mut().find(|job| job.map == map) {
            Some(queued) => queued.doc_version = doc_version,
            None => self.queue.push_back(ThumbnailJob { map, doc_version }),
        }
    }

    pub(super) fn has_queued(&self) -> bool {
        !self.queue.is_empty()
    }

    /// O próximo da fila, que passa a ser o que está sendo desenhado.
    pub(super) fn start_next(&mut self) -> Option<ThumbnailJob> {
        self.drawing = self.queue.pop_front();
        self.drawing.clone()
    }

    /// O trabalho acabou, com ou sem imagem.
    pub(super) fn finish(&mut self) {
        self.drawing = None;
    }

    /// Não tentar de novo esta versão nesta execução.
    pub(super) fn give_up(&mut self, job: ThumbnailJob) {
        self.given_up.insert((job.map, job.doc_version));
    }

    /// Tira a imagem de um mapa que ficou sem o que mostrar.
    pub(super) fn hide(&mut self, map: &MapId) {
        self.pictures.remove(map);
    }
}

pub(super) fn data_uri(png: &[u8]) -> String {
    format!("data:image/png;base64,{}", STANDARD.encode(png))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map() -> MapId {
        MapId::new("m-1")
    }

    #[test]
    fn a_shown_picture_is_a_png_data_uri_and_its_version_is_not_wanted() {
        let mut thumbnails = Thumbnails::default();
        thumbnails.show(map(), 2, b"png");
        assert_eq!(thumbnails.image(&map()), Some("data:image/png;base64,cG5n"));
        assert!(!thumbnails.wants(&map(), 2));
        assert!(thumbnails.wants(&map(), 3));
    }

    #[test]
    fn a_newer_request_takes_the_place_of_the_queued_one() {
        let mut thumbnails = Thumbnails::default();
        thumbnails.enqueue(map(), 1);
        thumbnails.enqueue(map(), 2);
        let next = thumbnails.start_next();
        assert_eq!(next.map(|job| job.doc_version), Some(2));
        assert!(!thumbnails.has_queued());
    }

    #[test]
    fn a_version_being_drawn_is_not_wanted_until_it_finishes() {
        let mut thumbnails = Thumbnails::default();
        thumbnails.enqueue(map(), 1);
        let _ = thumbnails.start_next();
        assert!(!thumbnails.wants(&map(), 1));
        thumbnails.finish();
        assert!(thumbnails.wants(&map(), 1));
    }

    #[test]
    fn a_given_up_version_is_not_wanted_but_the_next_one_is() {
        let mut thumbnails = Thumbnails::default();
        thumbnails.give_up(ThumbnailJob {
            map: map(),
            doc_version: 1,
        });
        assert!(!thumbnails.wants(&map(), 1));
        assert!(thumbnails.wants(&map(), 2));
    }

    #[test]
    fn a_hidden_map_has_no_image() {
        let mut thumbnails = Thumbnails::default();
        thumbnails.show(map(), 1, b"png");
        thumbnails.hide(&map());
        assert_eq!(thumbnails.image(&map()), None);
    }
}
