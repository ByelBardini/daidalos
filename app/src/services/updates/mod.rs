//! A atualização do app atrás da porta [`UpdateSource`]: checar a release
//! mais nova, baixar o instalador e rodá-lo. Só o `packager.rs` importa o
//! `cargo-packager-updater`.

mod packager;
mod scripted;

use std::future::Future;
use std::pin::Pin;

use tokio::sync::mpsc::UnboundedSender;

pub use packager::{PackagerUpdateSource, UPDATE_ENDPOINT, UPDATE_PUBLIC_KEY, app_update_source};
pub use scripted::ScriptedUpdateSource;

/// A versão de uma release, como o `latest.json` a anuncia.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::UpdateVersion;
///
/// assert_eq!(UpdateVersion::new("0.2.0").to_string(), "0.2.0");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateVersion(String);

impl UpdateVersion {
    /// A versão já conferida por quem leu o manifesto.
    ///
    /// # Examples
    ///
    /// Ver [`UpdateVersion`].
    #[must_use]
    pub fn new(version: impl Into<String>) -> Self {
        Self(version.into())
    }
}

impl std::fmt::Display for UpdateVersion {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// Um pedaço recebido do download: o tamanho dele (não o acumulado) e o do
/// instalador inteiro, quando o servidor diz.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::DownloadChunk;
///
/// let chunk = DownloadChunk { bytes: 512, total: Some(2048) };
/// assert_eq!(chunk.bytes, 512);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DownloadChunk {
    /// Bytes deste pedaço.
    pub bytes: u64,
    /// O `Content-Length`, se veio.
    pub total: Option<u64>,
}

/// Por que a atualização não andou; o texto é para o log.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::UpdateFailure;
///
/// let failure = UpdateFailure::Download("status 404".to_owned());
/// assert_eq!(failure.to_string(), "update download failed: status 404");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UpdateFailure {
    /// Não deu para ler a release mais nova (sem internet, sem release).
    #[error("update check failed: {0}")]
    Check(String),
    /// O download caiu ou a assinatura não confere.
    #[error("update download failed: {0}")]
    Download(String),
    /// O instalador não rodou.
    #[error("update install failed: {0}")]
    Install(String),
    /// Pediram para baixar ou instalar sem uma checagem que achasse versão.
    #[error("no newer version was found by a previous check")]
    NothingFound,
}

/// Futuro devolvido pelo [`UpdateSource`]: `Send` e em caixa, para caber em
/// `Arc<dyn UpdateSource>`.
pub type UpdateFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, UpdateFailure>> + Send + 'a>>;

/// A porta da atualização; o fake é o [`ScriptedUpdateSource`].
///
/// # Examples
///
/// ```no_run
/// use daidalos_app::services::{UpdateFailure, UpdateSource};
///
/// async fn newer(source: &dyn UpdateSource) -> Result<bool, UpdateFailure> {
///     Ok(source.check().await?.is_some())
/// }
/// ```
pub trait UpdateSource: Send + Sync {
    /// A versão mais nova que a instalada; `None` quando não há.
    fn check(&self) -> UpdateFuture<'_, Option<UpdateVersion>>;

    /// Baixa o instalador da versão achada pelo `check` e confere a
    /// assinatura; manda cada pedaço em `chunks` e o solta ao terminar.
    fn download(&self, chunks: UnboundedSender<DownloadChunk>) -> UpdateFuture<'_, Vec<u8>>;

    /// Roda o instalador. No app de verdade o processo **encerra** aqui.
    fn install(&self, package: Vec<u8>) -> UpdateFuture<'_, ()>;
}
