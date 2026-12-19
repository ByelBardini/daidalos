//! Objetos do mapa: o catálogo do set embutido e o cache local dos importados
//! (por hash, com nome e tamanho no índice). O diálogo de arquivo é o das
//! texturas ([`super::TextureFilePicker`]).

mod kits;
mod pack;
mod scatter_sets;
mod store;
mod tags;

pub use kits::{
    InMemoryKitFolder, InMemoryKitStore, Kit, KitAssetKind, KitFolder, KitFolderError,
    KitImportError, KitImportPorts, KitManifest, KitObject, KitObjectRules, KitPixelsPerCell,
    KitPlan, KitProgress, KitStore, KitStoreError, KitSummary, KitTexture, LocalKitFolder,
    LocalKitStore, MAX_KIT_IMAGES, ManifestProblem, OriginalPixels, PlannedAsset, SkipReason,
    SkippedFile, import_kit,
};
pub use pack::{ObjectPack, ObjectTheme, PackObject};
pub use scatter_sets::{
    InMemoryScatterSetStore, LocalScatterSetStore, ScatterSet, ScatterSetError, ScatterSetName,
    ScatterSetStore, ScatterSetStoreError, SetBrush, SetObject,
};
pub use store::{
    InMemoryObjectStore, LocalObjectStore, MAX_UPLOAD_WIDTH, MIN_UPLOAD_WIDTH, ObjectStore,
    ObjectStoreError, UploadedObject,
};
pub use tags::{
    AssetTagStore, AssetTagStoreError, AssetTags, InMemoryAssetTagStore, LocalAssetTagStore,
    TagCount,
};
