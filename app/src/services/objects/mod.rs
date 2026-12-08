//! Objetos do mapa: o catálogo do set embutido e o cache local dos importados
//! (por hash, com nome e tamanho no índice). O diálogo de arquivo é o das
//! texturas ([`super::TextureFilePicker`]).

mod pack;
mod store;

pub use pack::{ObjectPack, ObjectTheme, PackObject};
pub use store::{
    InMemoryObjectStore, LocalObjectStore, MAX_UPLOAD_WIDTH, MIN_UPLOAD_WIDTH, ObjectStore,
    ObjectStoreError, UploadedObject,
};
