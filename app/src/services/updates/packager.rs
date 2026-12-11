//! [`UpdateSource`] sobre o `cargo-packager-updater`: o `latest.json` da
//! release mais nova do GitHub, a assinatura minisign e o instalador NSIS. A
//! API dele é síncrona, então cada chamada roda em `spawn_blocking`.

use std::sync::{Arc, Mutex, PoisonError};

use cargo_packager_updater::semver::Version;
use cargo_packager_updater::url::Url;
use cargo_packager_updater::{Config, Update, UpdaterBuilder};
use tokio::sync::mpsc::UnboundedSender;
use tracing::warn;

use super::{DownloadChunk, UpdateFailure, UpdateFuture, UpdateSource, UpdateVersion};

/// Onde mora o manifesto da release mais nova.
pub const UPDATE_ENDPOINT: &str =
    "https://github.com/ByelBardini/daidalos/releases/latest/download/latest.json";

/// A chave pública que confere o instalador (o conteúdo do `.pub` do
/// `cargo packager signer generate`). Enquanto for o marcador, o app não
/// procura atualização.
pub const UPDATE_PUBLIC_KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDFCOTJBRkZGOUM4RjY1OEUKUldTT1pZK2MvNitTRy9qdytza2UzMkE1WGpCbFpFbHFnVUFreFV1eEpRVENJZ3d4aEtScVpjZ2EK";

/// Começo do marcador, separado para o texto inteiro só existir na constante
/// que o dono da chave edita (o CI procura por ele).
const PLACEHOLDER_PREFIX: &str = "SUBSTITUA_";

/// A porta do app: a release do GitHub, ou nenhuma checagem no build de debug
/// e enquanto a chave pública for o marcador.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::app_update_source;
///
/// let source = app_update_source();
/// # drop(source);
/// ```
#[must_use]
pub fn app_update_source() -> Arc<dyn UpdateSource> {
    source_for(UPDATE_PUBLIC_KEY, cfg!(debug_assertions))
}

fn source_for(public_key: &str, debug_build: bool) -> Arc<dyn UpdateSource> {
    if debug_build || public_key.starts_with(PLACEHOLDER_PREFIX) {
        return Arc::new(DisabledUpdateSource);
    }
    let version = env!("CARGO_PKG_VERSION");
    match PackagerUpdateSource::new(version, UPDATE_ENDPOINT, public_key) {
        Ok(source) => Arc::new(source),
        Err(failure) => disabled_after(&failure),
    }
}

fn disabled_after(failure: &UpdateFailure) -> Arc<dyn UpdateSource> {
    warn!(error = %failure, "updates are off");
    Arc::new(DisabledUpdateSource)
}

/// Nunca há versão nova.
struct DisabledUpdateSource;

impl UpdateSource for DisabledUpdateSource {
    fn check(&self) -> UpdateFuture<'_, Option<UpdateVersion>> {
        Box::pin(async { Ok(None) })
    }

    fn download(&self, _chunks: UnboundedSender<DownloadChunk>) -> UpdateFuture<'_, Vec<u8>> {
        Box::pin(async { Err(UpdateFailure::NothingFound) })
    }

    fn install(&self, _package: Vec<u8>) -> UpdateFuture<'_, ()> {
        Box::pin(async { Err(UpdateFailure::NothingFound) })
    }
}

/// A porta de verdade. Guarda a versão achada pelo `check` para o `download` e
/// o `install`.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::{PackagerUpdateSource, UPDATE_ENDPOINT};
///
/// assert!(PackagerUpdateSource::new("0.1.0", UPDATE_ENDPOINT, "key").is_ok());
/// ```
pub struct PackagerUpdateSource {
    current: Version,
    config: Config,
    found: Arc<Mutex<Option<Update>>>,
}

impl PackagerUpdateSource {
    /// Liga a versão instalada ao manifesto em `endpoint`.
    ///
    /// # Errors
    ///
    /// [`UpdateFailure::Check`] quando a versão não é semver ou o endereço não
    /// é uma URL.
    ///
    /// # Examples
    ///
    /// Ver [`PackagerUpdateSource`].
    pub fn new(
        current_version: &str,
        endpoint: &str,
        public_key: &str,
    ) -> Result<Self, UpdateFailure> {
        let current = Version::parse(current_version).map_err(|error| {
            UpdateFailure::Check(format!(
                "current version must be semver, got {current_version:?}: {error}"
            ))
        })?;
        let url = Url::parse(endpoint).map_err(|error| {
            UpdateFailure::Check(format!("endpoint must be a URL, got {endpoint:?}: {error}"))
        })?;
        Ok(Self {
            current,
            config: Config {
                endpoints: vec![url],
                pubkey: public_key.to_owned(),
                windows: None,
            },
            found: Arc::default(),
        })
    }

    fn found(&self) -> Result<Update, UpdateFailure> {
        let found = self.found.lock().unwrap_or_else(PoisonError::into_inner);
        found.clone().ok_or(UpdateFailure::NothingFound)
    }
}

impl UpdateSource for PackagerUpdateSource {
    fn check(&self) -> UpdateFuture<'_, Option<UpdateVersion>> {
        let builder = UpdaterBuilder::new(self.current.clone(), self.config.clone());
        let found = Arc::clone(&self.found);
        Box::pin(blocking(UpdateFailure::Check, move || {
            let update = builder.build()?.check()?;
            let version = update
                .as_ref()
                .map(|update| UpdateVersion::new(&update.version));
            *found.lock().unwrap_or_else(PoisonError::into_inner) = update;
            Ok(version)
        }))
    }

    fn download(&self, chunks: UnboundedSender<DownloadChunk>) -> UpdateFuture<'_, Vec<u8>> {
        let update = self.found();
        Box::pin(async move {
            let update = update?;
            blocking(UpdateFailure::Download, move || fetch(&update, chunks)).await
        })
    }

    fn install(&self, package: Vec<u8>) -> UpdateFuture<'_, ()> {
        let update = self.found();
        Box::pin(async move {
            let update = update?;
            blocking(UpdateFailure::Install, move || update.install(package)).await
        })
    }
}

/// Baixa o instalador e confere a assinatura, avisando cada pedaço.
fn fetch(
    update: &Update,
    chunks: UnboundedSender<DownloadChunk>,
) -> cargo_packager_updater::Result<Vec<u8>> {
    update.download_extended(move |read, total| report(&chunks, read, total), || {})
}

/// O `read` do download avisa até a leitura vazia do fim; ela não conta.
fn report(chunks: &UnboundedSender<DownloadChunk>, read: usize, total: Option<u64>) {
    let Ok(bytes) = u64::try_from(read) else {
        return;
    };
    if bytes > 0 {
        // Sem quem ouça o progresso, o download segue.
        let _ = chunks.send(DownloadChunk { bytes, total });
    }
}

/// Roda a chamada síncrona da lib fora das threads do runtime.
async fn blocking<T: Send + 'static>(
    failure: fn(String) -> UpdateFailure,
    work: impl FnOnce() -> cargo_packager_updater::Result<T> + Send + 'static,
) -> Result<T, UpdateFailure> {
    match tokio::task::spawn_blocking(work).await {
        Ok(result) => result.map_err(|error| failure(error.to_string())),
        Err(error) => Err(failure(error.to_string())),
    }
}

#[cfg(test)]
mod tests;
