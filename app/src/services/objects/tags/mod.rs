//! Tags dos objetos (set, importados e kits): as que o usuário grava e a regra
//! das que valem quando ele não mexeu.

mod effective;
mod store;

pub use effective::{AssetTags, TagCount};
pub use store::{AssetTagStore, AssetTagStoreError, InMemoryAssetTagStore, LocalAssetTagStore};

#[cfg(test)]
mod tests;
