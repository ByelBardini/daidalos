//! I/O do app atrás de traits: a biblioteca (e a abertura dela no SQLite
//! local), o relógio de parede, o sorteio dos ids do documento, as texturas
//! (pacote, cache por hash e diálogo de arquivo), os objetos (set embutido e
//! cache dos importados), o cache das miniaturas, os sprites de porta e
//! janela, a exportação (onde salvar, gravar, as imagens do desenho e mostrar
//! na pasta), a área de transferência de texto, a atualização do app (checar, baixar, instalar) e a janela sem
//! moldura (o único lugar que usa `dioxus::desktop`).

mod data_folder;
mod export;
mod file_lock;
mod id_source;
mod library_repository;
mod local_library;
mod objects;
mod openings;
mod text_clipboard;
mod textures;
mod thumbnails;
mod updates;
mod wall_clock;
mod window_chrome;

pub use data_folder::{
    APP_FOLDER, MigrationError, awaits_migration, data_base, migrate_data_folder,
};
pub use export::{
    ExplorerFileRevealer, ExportFile, ExportSink, FileRevealer, InMemoryExportSink,
    LocalExportSink, NativeSavePicker, PackRenderAssets, RecordingFileRevealer, RevealError,
    SaveAnswer, SaveKind, SavePicker, ScriptedSavePicker, SinkError, suggested_file_stem,
};
pub use id_source::{IdSource, UuidV7IdSource};
pub use library_repository::{LibraryFailure, LibraryFuture, LibraryOpener, LibraryRepository};
pub use local_library::{
    LocalDatabase, LocalDatabaseError, LocalFolders, LocalLibraryOpener, LocalLibraryRepository,
    LocalMaps, LocalTags, LocalTrash, PurgeReport, library_path,
};
pub use objects::{
    AssetTagStore, AssetTagStoreError, AssetTags, InMemoryAssetTagStore, InMemoryKitFolder,
    InMemoryKitStore, InMemoryObjectStore, InMemoryScatterSetStore, Kit, KitAssetKind, KitFolder,
    KitFolderError, KitImportError, KitImportPorts, KitManifest, KitObject, KitObjectRules,
    KitPixelsPerCell, KitPlan, KitProgress, KitStore, KitStoreError, KitSummary, KitTexture,
    LocalAssetTagStore, LocalKitFolder, LocalKitStore, LocalObjectStore, LocalScatterSetStore,
    MAX_KIT_IMAGES, MAX_UPLOAD_WIDTH, MIN_UPLOAD_WIDTH, ManifestProblem, ObjectPack, ObjectStore,
    ObjectStoreError, ObjectTheme, OriginalPixels, PackObject, PlannedAsset, ScatterSet,
    ScatterSetError, ScatterSetName, ScatterSetStore, ScatterSetStoreError, SetBrush, SetObject,
    SkipReason, SkippedFile, TagCount, UploadedObject, import_kit,
};
pub use openings::OpeningPack;
pub use text_clipboard::{
    ClipboardError, ClipboardFuture, RecordingClipboard, SystemClipboard, TextClipboard,
    running_program_path,
};
pub use textures::{
    FilePickError, InMemoryTextureStore, KitFolderPicker, LocalTextureStore, NativeFilePicker,
    NativeFolderPicker, PackTexture, PickedTexture, ScriptedFilePicker, ScriptedFolderPicker,
    TextureFilePicker, TexturePack, TextureStore, TextureStoreError,
};
pub use thumbnails::{
    InMemoryThumbnailStore, LocalThumbnailStore, ThumbnailStore, ThumbnailStoreError,
};
pub use updates::{
    DownloadChunk, PackagerUpdateSource, ScriptedUpdateSource, UPDATE_ENDPOINT, UPDATE_PUBLIC_KEY,
    UpdateFailure, UpdateFuture, UpdateSource, UpdateVersion, app_update_source,
};
pub use wall_clock::{SystemWallClock, WallClock};
pub use window_chrome::{
    DesktopWindowChrome, WindowChrome, WindowChromeHandle, use_desktop_window_chrome,
};
