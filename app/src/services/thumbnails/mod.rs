//! Cache das miniaturas da biblioteca: uma imagem por mapa, com a versão do
//! documento no nome do arquivo. É dado derivado, então pode ser refeito.

mod local;
mod memory;
mod store;

pub use local::LocalThumbnailStore;
pub use memory::InMemoryThumbnailStore;
pub use store::{ThumbnailStore, ThumbnailStoreError};

#[cfg(test)]
mod tests;
