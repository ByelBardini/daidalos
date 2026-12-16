//! Kits de assets: uma pasta de imagens que vira objetos e texturas de uma vez.

mod folder;
mod importer;
mod manifest;
mod plan;
mod store;

pub use folder::{InMemoryKitFolder, KitFolder, KitFolderError, LocalKitFolder};
pub use importer::{
    KitImportError, KitImportPorts, KitProgress, KitSummary, MAX_KIT_IMAGES, SkipReason,
    SkippedFile, import_kit,
};
pub use manifest::{KitManifest, KitObjectRules, KitPixelsPerCell, ManifestProblem};
pub use plan::{KitAssetKind, KitPlan, OriginalPixels, PlannedAsset};
pub use store::{
    InMemoryKitStore, Kit, KitObject, KitStore, KitStoreError, KitTexture, LocalKitStore,
};
