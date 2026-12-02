//! I/O do app atrás de traits: a API do auth (o único lugar do cliente HTTP),
//! o cofre do token, o endereço do server fixado no build e a janela sem
//! moldura (o único lugar que usa `dioxus::desktop`).

mod auth_api;
mod credentials;
mod server_url;
mod window_chrome;

pub use auth_api::{
    AuthApi, AuthFailure, AuthFuture, HttpAuthApi, HttpClientBuildError, SessionToken,
};
pub use credentials::{
    CredentialError, CredentialOperation, CredentialStore, KeyringCredentialStore,
};
pub use server_url::{ServerUrl, ServerUrlError};
pub use window_chrome::{
    DesktopWindowChrome, WindowChrome, WindowChromeHandle, use_desktop_window_chrome,
};
