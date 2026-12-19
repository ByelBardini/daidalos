//! Importação de uma pasta como kit: planeja, reduz, guarda as imagens por hash
//! e grava o índice. Síncrona: quem chama a roda numa thread.

use std::sync::atomic::{AtomicBool, Ordering};

use daidalos_core::texture::fit_texture_image;
use daidalos_core::texture::{FitError, FittedImage, TextureImage, TextureImageError};

use super::folder::{KitFolder, KitFolderError};
use super::manifest::ManifestProblem;
use super::plan::{KitAssetKind, KitPlan, OriginalPixels, PlannedAsset};
use super::store::{Kit, KitObject, KitStore, KitStoreError, KitTexture};
use crate::services::objects::ObjectStore;
use crate::services::textures::{TextureStore, TextureStoreError};

/// Maior número de imagens numa pasta de kit.
///
/// # Examples
///
/// ```
/// assert_eq!(daidalos_app::services::MAX_KIT_IMAGES, 2000);
/// ```
pub const MAX_KIT_IMAGES: usize = 2000;

const MANIFEST_FILE: &str = "kit.json";

/// De onde a importação lê e onde ela grava.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::{
///     InMemoryKitFolder, InMemoryKitStore, InMemoryObjectStore, InMemoryTextureStore,
///     KitImportPorts,
/// };
///
/// let ports = KitImportPorts {
///     folder: &InMemoryKitFolder::new("Gelo"),
///     objects: &InMemoryObjectStore::default(),
///     textures: &InMemoryTextureStore::default(),
///     kits: &InMemoryKitStore::default(),
/// };
/// assert_eq!(ports.folder.name(), "Gelo");
/// ```
#[derive(Clone, Copy)]
pub struct KitImportPorts<'a> {
    /// A pasta escolhida.
    pub folder: &'a dyn KitFolder,
    /// Cache das imagens dos objetos.
    pub objects: &'a dyn ObjectStore,
    /// Cache das imagens das texturas.
    pub textures: &'a dyn TextureStore,
    /// Índice dos kits.
    pub kits: &'a dyn KitStore,
}

/// Quantas imagens da pasta já passaram, lidas ou puladas.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::KitProgress;
///
/// let progress = KitProgress { name: "Gelo", done: 47, total: 128 };
/// assert!(progress.done < progress.total);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KitProgress<'a> {
    /// Nome do kit, já com o do `kit.json`.
    pub name: &'a str,
    /// Imagens já tratadas.
    pub done: usize,
    /// Imagens da pasta.
    pub total: usize,
}

/// Por que um arquivo da pasta ficou de fora.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::SkipReason;
///
/// let reason = SkipReason::Unplaceable { width: 4000, height: 2 };
/// assert!(reason.to_string().contains("4000 x 2"));
/// ```
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum SkipReason {
    /// O arquivo está na pasta e não pôde ser lido.
    #[error("file must be readable, failed: {reason}")]
    Unreadable {
        /// Motivo devolvido pelo sistema.
        reason: String,
    },
    /// Lado grande demais até para decodificar e reduzir.
    #[error("image to reduce must fit the reducer's side limit, got {width} x {height} px")]
    SourceTooLarge {
        /// Largura do arquivo.
        width: u32,
        /// Altura do arquivo.
        height: u32,
    },
    /// Não é PNG, JPEG ou WebP, ou está corrompido.
    #[error(transparent)]
    Image(TextureImageError),
    /// Imagem de objeto cuja proporção não cabe na faixa de células.
    #[error("object image must fit 0.1..=40 cells without distortion, got {width} x {height} px")]
    Unplaceable {
        /// Largura do arquivo, em pixels.
        width: u32,
        /// Altura do arquivo, em pixels.
        height: u32,
    },
}

impl From<FitError> for SkipReason {
    fn from(error: FitError) -> Self {
        match error {
            FitError::SourceTooLarge { width, height } => Self::SourceTooLarge { width, height },
            FitError::Image(error) => Self::Image(error),
        }
    }
}

/// Um arquivo que não entrou no kit.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::{SkipReason, SkippedFile};
///
/// let file = SkippedFile {
///     path: "moveis/trono.png".to_owned(),
///     reason: SkipReason::Unreadable { reason: "locked".to_owned() },
/// };
/// assert_eq!(file.path, "moveis/trono.png");
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct SkippedFile {
    /// Caminho relativo à pasta do kit, com `/`.
    pub path: String,
    /// Por que ficou de fora.
    pub reason: SkipReason,
}

/// O que a importação fez, para a tela do fim.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::KitSummary;
///
/// let summary = KitSummary::default();
/// assert!(summary.skipped.is_empty());
/// ```
#[derive(Debug, Clone, Default, PartialEq)]
pub struct KitSummary {
    /// Nome com que o kit foi gravado.
    pub name: String,
    /// Objetos que entraram.
    pub objects: usize,
    /// Texturas que entraram.
    pub textures: usize,
    /// Das que entraram, quantas o app reduziu.
    pub reduced: usize,
    /// Os arquivos que ficaram de fora, na ordem do plano.
    pub skipped: Vec<SkippedFile>,
    /// Por que o `kit.json` foi ignorado, quando foi.
    pub manifest_problem: Option<ManifestProblem>,
}

/// A importação não gravou kit nenhum.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::KitImportError;
///
/// let error = KitImportError::TooManyImages { count: 2001, limit: 2000 };
/// assert!(error.to_string().contains("2001"));
/// ```
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum KitImportError {
    /// A pasta não pôde ser listada.
    #[error(transparent)]
    Folder(#[from] KitFolderError),
    /// O índice dos kits não pôde ser lido ou gravado.
    #[error(transparent)]
    Index(#[from] KitStoreError),
    /// Nenhuma imagem da pasta entrou, por não haver ou por todas falharem.
    #[error(
        "kit folder must have at least one usable PNG, JPEG or WebP image, got none in {folder}"
    )]
    NoImages {
        /// Nome da pasta escolhida.
        folder: String,
    },
    /// A pasta passa de [`MAX_KIT_IMAGES`].
    #[error("kit folder must have at most {limit} images, got {count}")]
    TooManyImages {
        /// Imagens encontradas.
        count: usize,
        /// O limite.
        limit: usize,
    },
    /// Uma imagem válida não pôde ser guardada no cache (disco cheio, permissão).
    #[error("image {path} must be storable in the cache, failed: {reason}")]
    ImageStore {
        /// Caminho relativo da imagem na pasta do kit.
        path: String,
        /// Motivo dado pelo cache.
        reason: String,
    },
    /// O usuário cancelou antes de o kit ser gravado.
    #[error("kit import was cancelled before the kit was saved")]
    Cancelled,
}

/// Importa a pasta de `ports` como um kit e o grava, substituindo o de mesmo
/// nome. Uma imagem por vez na memória. `progress` é chamado com `done = 0` e
/// depois de cada imagem; `cancel` é conferido antes de cada imagem e antes de
/// gravar o índice. Uma imagem que não serve vai para [`KitSummary::skipped`].
///
/// # Errors
///
/// [`KitImportError`], sempre sem mudar o índice. Imagens já guardadas por hash
/// antes do erro ou do cancelamento ficam no cache, sem aparecer em lista.
///
/// # Examples
///
/// ```
/// use std::sync::atomic::AtomicBool;
///
/// use daidalos_app::services::{
///     InMemoryKitFolder, InMemoryKitStore, InMemoryObjectStore, InMemoryTextureStore,
///     KitImportError, KitImportPorts, import_kit,
/// };
///
/// let ports = KitImportPorts {
///     folder: &InMemoryKitFolder::new("Notas"),
///     objects: &InMemoryObjectStore::default(),
///     textures: &InMemoryTextureStore::default(),
///     kits: &InMemoryKitStore::default(),
/// };
/// let result = import_kit(&ports, &AtomicBool::new(false), |_| {});
/// assert_eq!(result, Err(KitImportError::NoImages { folder: "Notas".to_owned() }));
/// ```
pub fn import_kit(
    ports: &KitImportPorts<'_>,
    cancel: &AtomicBool,
    mut progress: impl FnMut(KitProgress<'_>),
) -> Result<KitSummary, KitImportError> {
    // Índice ilegível falha aqui, antes de decodificar e gravar uma pasta inteira.
    ports.kits.list()?;
    let (plan, unread_manifest) = planned(ports.folder)?;
    let mut draft = KitDraft::new(&plan, unread_manifest);
    let total = plan.entries.len();
    let name = plan.name.as_str();
    progress(KitProgress {
        name,
        done: 0,
        total,
    });
    for (index, entry) in plan.entries.iter().enumerate() {
        ensure_running(cancel)?;
        draft.take(ports, entry)?;
        let done = index + 1;
        progress(KitProgress { name, done, total });
    }
    ensure_running(cancel)?;
    draft.save(ports)
}

fn ensure_running(cancel: &AtomicBool) -> Result<(), KitImportError> {
    if cancel.load(Ordering::Relaxed) {
        return Err(KitImportError::Cancelled);
    }
    Ok(())
}

/// O plano da pasta e, à parte, o `kit.json` que está lá e não pôde ser lido.
fn planned(folder: &dyn KitFolder) -> Result<(KitPlan, Option<SkippedFile>), KitImportError> {
    let paths = folder.paths()?;
    let (manifest, unread) = read_manifest(folder, &paths);
    let plan = KitPlan::from_folder(&folder.name(), &paths, manifest.as_deref());
    let count = plan.entries.len();
    if count > MAX_KIT_IMAGES {
        let limit = MAX_KIT_IMAGES;
        return Err(KitImportError::TooManyImages { count, limit });
    }
    Ok((plan, unread))
}

fn read_manifest(
    folder: &dyn KitFolder,
    paths: &[String],
) -> (Option<String>, Option<SkippedFile>) {
    let listed = paths
        .iter()
        .find(|path| path.eq_ignore_ascii_case(MANIFEST_FILE));
    let Some(path) = listed else {
        return (None, None);
    };
    match folder.read(path) {
        // Com perda: um arquivo que não é UTF-8 precisa chegar ao plano para virar `problem`.
        Ok(bytes) => (Some(String::from_utf8_lossy(&bytes).into_owned()), None),
        Err(error) => (None, Some(unreadable(path, error))),
    }
}

fn unreadable(path: &str, error: KitFolderError) -> SkippedFile {
    SkippedFile {
        path: path.to_owned(),
        reason: SkipReason::Unreadable {
            reason: error.reason,
        },
    }
}

/// Por que uma imagem não entrou: o arquivo não serve (a importação segue) ou o
/// cache falhou (a importação para).
enum Refusal {
    Skip(SkipReason),
    Abort(String),
}

/// O kit e o resumo enquanto as imagens vão entrando.
struct KitDraft<'a> {
    plan: &'a KitPlan,
    kit: Kit,
    summary: KitSummary,
}

impl<'a> KitDraft<'a> {
    fn new(plan: &'a KitPlan, unread_manifest: Option<SkippedFile>) -> Self {
        Self {
            plan,
            kit: Kit {
                name: plan.name.clone(),
                objects: Vec::new(),
                textures: Vec::new(),
            },
            summary: KitSummary {
                name: plan.name.clone(),
                skipped: unread_manifest.into_iter().collect(),
                manifest_problem: plan.problem.clone(),
                ..KitSummary::default()
            },
        }
    }

    fn take(
        &mut self,
        ports: &KitImportPorts<'_>,
        entry: &PlannedAsset,
    ) -> Result<(), KitImportError> {
        let bytes = match ports.folder.read(&entry.path) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.summary.skipped.push(unreadable(&entry.path, error));
                return Ok(());
            }
        };
        match self.add(ports, entry, &bytes) {
            Ok(reduced) => self.summary.reduced += usize::from(reduced),
            Err(Refusal::Skip(reason)) => self.summary.skipped.push(SkippedFile {
                path: entry.path.clone(),
                reason,
            }),
            Err(Refusal::Abort(reason)) => {
                let path = entry.path.clone();
                return Err(KitImportError::ImageStore { path, reason });
            }
        }
        Ok(())
    }

    /// Se a imagem entrou reduzida.
    fn add(
        &mut self,
        ports: &KitImportPorts<'_>,
        entry: &PlannedAsset,
        bytes: &[u8],
    ) -> Result<bool, Refusal> {
        let fitted = fit_texture_image(bytes).map_err(|error| Refusal::Skip(error.into()))?;
        match entry.kind {
            KitAssetKind::Object => {
                let object = self.kept_object(ports.objects, entry, &fitted)?;
                self.kit.objects.push(object);
            }
            KitAssetKind::Texture => {
                let texture = kept_texture(ports.textures, entry, &fitted)?;
                self.kit.textures.push(texture);
            }
        }
        Ok(fitted.reduced)
    }

    fn kept_object(
        &self,
        objects: &dyn ObjectStore,
        entry: &PlannedAsset,
        fitted: &FittedImage,
    ) -> Result<KitObject, Refusal> {
        let (width, height) = (fitted.original_width, fitted.original_height);
        let size = self
            .plan
            .object_size(entry, OriginalPixels { width, height })
            .ok_or(Refusal::Skip(SkipReason::Unplaceable { width, height }))?;
        let image = objects
            .keep(&fitted.bytes)
            .map_err(|error| Refusal::Abort(error.to_string()))?;
        Ok(KitObject {
            hash: image.hash,
            name: entry.name.clone(),
            group: entry.group.clone(),
            size,
            light: entry.light,
            blocks_light: entry.blocks_light,
            tags: entry.tags.clone(),
        })
    }

    fn save(mut self, ports: &KitImportPorts<'_>) -> Result<KitSummary, KitImportError> {
        self.summary.objects = self.kit.objects.len();
        self.summary.textures = self.kit.textures.len();
        if self.summary.objects + self.summary.textures == 0 {
            let folder = ports.folder.name();
            return Err(KitImportError::NoImages { folder });
        }
        ports.kits.save(self.kit)?;
        Ok(self.summary)
    }
}

fn kept_texture(
    textures: &dyn TextureStore,
    entry: &PlannedAsset,
    fitted: &FittedImage,
) -> Result<KitTexture, Refusal> {
    let image: TextureImage = textures
        .import(&fitted.bytes)
        .map_err(|error: TextureStoreError| Refusal::Abort(error.to_string()))?;
    Ok(KitTexture {
        hash: image.hash,
        name: entry.name.clone(),
        group: entry.group.clone(),
        average: image.average,
    })
}

#[cfg(test)]
mod tests;
