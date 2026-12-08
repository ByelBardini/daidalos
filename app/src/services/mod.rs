//! I/O do app atrás de traits: o transporte HTTP (o único lugar do cliente
//! `reqwest`), a API do auth, o repositório da biblioteca, o relógio de parede,
//! o sorteio dos ids do documento, as texturas (pacote, cache por hash e diálogo de arquivo),
//! os objetos (set embutido e cache dos importados),
//! o cofre do token, o endereço do server fixado no build e a janela sem
//! moldura (o único lugar que usa `dioxus::desktop`).

mod auth_api;
mod credentials;
mod http_transport;
mod id_source;
mod library_repository;
mod objects;
mod remote_library;
mod server_url;
mod textures;
mod wall_clock;
mod window_chrome;

pub use auth_api::{AuthApi, AuthFailure, AuthFuture, HttpAuthApi, SessionToken};
pub use credentials::{
    CredentialError, CredentialOperation, CredentialStore, KeyringCredentialStore,
};
pub use http_transport::HttpClientBuildError;
pub use id_source::{IdSource, UuidV7IdSource};
pub use library_repository::{LibraryFailure, LibraryFuture, LibraryRepository};
pub use objects::{
    InMemoryObjectStore, LocalObjectStore, MAX_UPLOAD_WIDTH, MIN_UPLOAD_WIDTH, ObjectPack,
    ObjectStore, ObjectStoreError, ObjectTheme, PackObject, UploadedObject,
};
pub use remote_library::RemoteLibraryRepository;
pub use server_url::{ServerUrl, ServerUrlError};
pub use textures::{
    FilePickError, InMemoryTextureStore, LocalTextureStore, NativeFilePicker, PackTexture,
    PickedTexture, ScriptedFilePicker, TextureFilePicker, TexturePack, TextureStore,
    TextureStoreError,
};
pub use wall_clock::{SystemWallClock, WallClock};
pub use window_chrome::{
    DesktopWindowChrome, WindowChrome, WindowChromeHandle, use_desktop_window_chrome,
};
