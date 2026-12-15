//! I/O do app atrás de traits: a biblioteca (e a abertura dela no SQLite
//! local), o relógio de parede, o sorteio dos ids do documento, as texturas
//! (pacote, cache por hash e diálogo de arquivo), os objetos (set embutido e
//! cache dos importados), a exportação (onde salvar, gravar, as imagens do
//! desenho e mostrar na pasta), a atualização do app (checar, baixar,
//! instalar) e a janela sem moldura (o único lugar que usa `dioxus::desktop`).

mod export;
mod id_source;
mod library_repository;
mod local_library;
mod objects;
mod textures;
mod updates;
mod wall_clock;
mod window_chrome;

pub use export::{
    ExplorerFileRevealer, ExportFile, ExportSink, FileRevealer, InMemoryExportSink,
    LocalExportSink, NativeSavePicker, PackRenderAssets, RecordingFileRevealer, RevealError,
    SavePicker, ScriptedSavePicker, SinkError, suggested_file_stem,
};
pub use id_source::{IdSource, UuidV7IdSource};
pub use library_repository::{LibraryFailure, LibraryFuture, LibraryOpener, LibraryRepository};
pub use local_library::{
    LocalDatabase, LocalDatabaseError, LocalFolders, LocalLibraryOpener, LocalLibraryRepository,
    LocalMaps, LocalTags, LocalTrash, PurgeReport, library_path,
};
pub use objects::{
    InMemoryObjectStore, LocalObjectStore, MAX_UPLOAD_WIDTH, MIN_UPLOAD_WIDTH, ObjectPack,
    ObjectStore, ObjectStoreError, ObjectTheme, PackObject, UploadedObject,
};
pub use textures::{
    FilePickError, InMemoryTextureStore, LocalTextureStore, NativeFilePicker, PackTexture,
    PickedTexture, ScriptedFilePicker, TextureFilePicker, TexturePack, TextureStore,
    TextureStoreError,
};
pub use updates::{
    DownloadChunk, PackagerUpdateSource, ScriptedUpdateSource, UPDATE_ENDPOINT, UPDATE_PUBLIC_KEY,
    UpdateFailure, UpdateFuture, UpdateSource, UpdateVersion, app_update_source,
};
pub use wall_clock::{SystemWallClock, WallClock};
pub use window_chrome::{
    DesktopWindowChrome, WindowChrome, WindowChromeHandle, use_desktop_window_chrome,
};
