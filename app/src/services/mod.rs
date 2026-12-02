//! I/O do app atrás de traits: a API do auth (o único lugar do cliente HTTP),
//! o cofre do token e o endereço do server fixado no build.

mod auth_api;
mod credentials;
mod server_url;

pub use auth_api::{
    AuthApi, AuthFailure, AuthFuture, HttpAuthApi, HttpClientBuildError, SessionToken,
};
pub use credentials::{
    CredentialError, CredentialOperation, CredentialStore, KeyringCredentialStore,
};
pub use server_url::{ServerUrl, ServerUrlError};
