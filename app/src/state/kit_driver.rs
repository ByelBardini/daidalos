//! Roda a importação de um kit fora da thread da interface e mantém o catálogo
//! em dia: pergunta a pasta, entrega o trabalho ao executor, publica o estado e
//! relê o índice depois de importar ou remover.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use dioxus::prelude::*;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use super::export_job::{ExportExecutor, ThreadExecutor};
use super::kit_import::{
    KitCatalog, KitFailure, KitImportStatus, KitJobEvent, KitJobUpdate, KitReporter, KitRevision,
    KitWork,
};
use crate::services::{
    InMemoryKitFolder, InMemoryObjectStore, InMemoryTextureStore, KitFolder, KitFolderPicker,
    KitImportError, KitStore, KitStoreError, KitSummary, LocalKitFolder, ObjectStore,
    ScriptedFolderPicker, TextureStore,
};

/// Porta que transforma o caminho escolhido no diálogo numa pasta legível.
///
/// # Examples
///
/// ```
/// use std::path::Path;
///
/// use daidalos_app::state::{KitFolderOpener, LocalKitFolderOpener};
///
/// let folder = LocalKitFolderOpener.open(Path::new("Masmorra"));
/// assert_eq!(folder.name(), "Masmorra");
/// ```
pub trait KitFolderOpener {
    /// A pasta em `path`; nada é lido aqui.
    fn open(&self, path: &Path) -> Arc<dyn KitFolder>;
}

/// As pastas do disco.
///
/// # Examples
///
/// Ver [`KitFolderOpener`].
#[derive(Debug, Clone, Copy, Default)]
pub struct LocalKitFolderOpener;

impl KitFolderOpener for LocalKitFolderOpener {
    fn open(&self, path: &Path) -> Arc<dyn KitFolder> {
        Arc::new(LocalKitFolder::at(path.to_path_buf()))
    }
}

/// Fake de teste: qualquer caminho abre como uma pasta sem arquivos.
///
/// # Examples
///
/// ```
/// use std::path::Path;
///
/// use daidalos_app::state::{EmptyKitFolderOpener, KitFolderOpener};
///
/// let folder = EmptyKitFolderOpener.open(Path::new("x"));
/// assert!(folder.paths().is_ok_and(|paths| paths.is_empty()));
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct EmptyKitFolderOpener;

impl KitFolderOpener for EmptyKitFolderOpener {
    fn open(&self, _path: &Path) -> Arc<dyn KitFolder> {
        Arc::new(InMemoryKitFolder::new("vazia"))
    }
}

/// O I/O de que os kits precisam, cada um atrás da sua porta.
#[derive(Clone)]
pub struct KitPorts {
    /// O diálogo de pasta.
    pub picker: Arc<dyn KitFolderPicker>,
    /// Quem abre a pasta escolhida.
    pub folders: Arc<dyn KitFolderOpener>,
    /// O índice dos kits: uma instância só, dividida com o trabalho.
    pub kits: Arc<dyn KitStore>,
    /// O cache das imagens dos objetos.
    pub objects: Arc<dyn ObjectStore + Send + Sync>,
    /// O cache das imagens das texturas.
    pub textures: Arc<dyn TextureStore + Send + Sync>,
    /// Onde o trabalho roda.
    pub executor: Arc<dyn ExportExecutor>,
}

impl KitPorts {
    /// Portas sem disco e sem diálogo sobre o índice `kits`, para testes de
    /// tela: o "Importar kit…" responde que o usuário desistiu.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use daidalos_app::services::InMemoryKitStore;
    /// use daidalos_app::state::KitPorts;
    ///
    /// let ports = KitPorts::in_memory(Arc::new(InMemoryKitStore::default()));
    /// assert_eq!(ports.picker.pick(), None);
    /// ```
    #[must_use]
    pub fn in_memory(kits: Arc<dyn KitStore>) -> Self {
        Self {
            picker: Arc::new(ScriptedFolderPicker::new(Vec::new())),
            folders: Arc::new(EmptyKitFolderOpener),
            kits,
            objects: Arc::new(InMemoryObjectStore::default()),
            textures: Arc::new(InMemoryTextureStore::default()),
            executor: Arc::new(ThreadExecutor),
        }
    }
}

/// O trabalho que está valendo.
struct CurrentKitJob {
    id: u64,
    cancelled: Arc<AtomicBool>,
}

#[derive(Default)]
struct KitJobs {
    started: u64,
    current: Option<CurrentKitJob>,
}

/// Dono dos kits enquanto o app vive, uma importação por vez. Clonar divide o
/// mesmo estado. [`KitDriver::run`] tem de rodar numa tarefa que sobreviva à
/// troca de tela ([`use_kit_contexts`] cuida disso).
///
/// # Examples
///
/// ```no_run
/// use daidalos_app::state::KitDriver;
///
/// fn import_then_remove(driver: &KitDriver) {
///     driver.start();
///     driver.cancel();
///     let _ = driver.remove("Navio pirata");
/// }
/// ```
#[derive(Clone)]
pub struct KitDriver {
    ports: KitPorts,
    status: Signal<KitImportStatus>,
    catalog: Signal<KitCatalog>,
    revision: Signal<KitRevision>,
    sender: UnboundedSender<KitJobEvent>,
    events: Arc<Mutex<Option<UnboundedReceiver<KitJobEvent>>>>,
    jobs: Arc<Mutex<KitJobs>>,
    turn: Arc<Mutex<()>>,
}

impl PartialEq for KitDriver {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.jobs, &other.jobs)
    }
}

fn lock<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

impl KitDriver {
    /// Liga as portas aos três estados que as telas leem.
    ///
    /// # Examples
    ///
    /// Ver [`use_kit_contexts`], que cria os signals e o driver.
    #[must_use]
    pub fn new(
        ports: KitPorts,
        status: Signal<KitImportStatus>,
        catalog: Signal<KitCatalog>,
        revision: Signal<KitRevision>,
    ) -> Self {
        let (sender, events) = unbounded_channel();
        Self {
            ports,
            status,
            catalog,
            revision,
            sender,
            events: Arc::new(Mutex::new(Some(events))),
            jobs: Arc::default(),
            turn: Arc::default(),
        }
    }

    /// "Importar kit…": pergunta a pasta e a importa em segundo plano.
    /// Desistir no diálogo não muda nada; com um trabalho rodando, nada.
    ///
    /// # Examples
    ///
    /// Ver [`KitDriver`].
    pub fn start(&self) {
        if self.is_running() {
            return;
        }
        let Some(path) = self.ports.picker.pick() else {
            return;
        };
        let folder = self.ports.folders.open(&path);
        let (cancelled, reporter) = self.enlist(folder.name());
        let work = KitWork {
            folder,
            objects: Arc::clone(&self.ports.objects),
            textures: Arc::clone(&self.ports.textures),
            kits: Arc::clone(&self.ports.kits),
            cancelled,
            turn: Arc::clone(&self.turn),
        };
        self.ports
            .executor
            .run(Box::new(move || work.run(reporter)));
    }

    /// "Cancelar": o trabalho para antes da próxima imagem.
    ///
    /// # Examples
    ///
    /// Ver [`KitDriver`].
    pub fn cancel(&self) {
        let Some(job) = lock(&self.jobs).current.take() else {
            return;
        };
        job.cancelled.store(true, Ordering::SeqCst);
        self.publish(KitImportStatus::Idle);
    }

    /// "Dispensar": tira da tela o resumo ou o erro.
    ///
    /// # Examples
    ///
    /// Ver [`KitDriver`].
    pub fn dismiss(&self) {
        if !self.is_running() {
            self.publish(KitImportStatus::Idle);
        }
    }

    /// "Remover kit": tira `name` do índice e relê o catálogo.
    ///
    /// # Errors
    ///
    /// [`KitStoreError`] quando o índice não pôde ser lido ou gravado.
    ///
    /// # Examples
    ///
    /// Ver [`KitDriver`].
    pub fn remove(&self, name: &str) -> Result<(), KitStoreError> {
        let removed = self.ports.kits.remove(name);
        self.reread();
        removed
    }

    /// "Tentar de novo" da lista: relê o índice.
    ///
    /// # Examples
    ///
    /// Ver [`KitDriver`].
    pub fn retry(&self) {
        self.reread();
    }

    /// Leva ao estado o que os trabalhos vão avisando. Não termina; só a
    /// primeira chamada ouve.
    ///
    /// # Examples
    ///
    /// Ver [`KitDriver`].
    pub async fn run(&self) {
        let Some(mut events) = lock(&self.events).take() else {
            return;
        };
        while let Some(event) = events.recv().await {
            self.apply(event);
        }
    }

    fn is_running(&self) -> bool {
        lock(&self.jobs).current.is_some()
    }

    fn publish(&self, next: KitImportStatus) {
        let mut status = self.status;
        status.set(next);
    }

    fn reread(&self) {
        let mut catalog = self.catalog;
        catalog.set(KitCatalog::read(&*self.ports.kits));
        let next = self.revision.peek().next();
        let mut revision = self.revision;
        revision.set(next);
    }

    /// Faz de um trabalho novo o que vale; devolve a marca de cancelar e quem
    /// fala por ele.
    fn enlist(&self, folder_name: String) -> (Arc<AtomicBool>, KitReporter) {
        self.publish(KitImportStatus::Running {
            name: kit_name_of(folder_name),
            done: 0,
            total: 0,
        });
        let cancelled = Arc::new(AtomicBool::new(false));
        let mut jobs = lock(&self.jobs);
        jobs.started += 1;
        let id = jobs.started;
        jobs.current = Some(CurrentKitJob {
            id,
            cancelled: Arc::clone(&cancelled),
        });
        (cancelled, KitReporter::new(id, self.sender.clone()))
    }

    fn apply(&self, event: KitJobEvent) {
        match event.update {
            KitJobUpdate::Progress { name, done, total } => {
                self.advance(event.job, KitImportStatus::Running { name, done, total });
            }
            KitJobUpdate::Finished(outcome) => self.finish(event.job, outcome),
        }
    }

    /// Um trabalho cancelado ou antigo não fala mais pelo estado.
    fn advance(&self, job: u64, next: KitImportStatus) {
        let current = lock(&self.jobs).current.as_ref().map(|current| current.id);
        if current == Some(job) {
            self.publish(next);
        }
    }

    /// O catálogo é relido antes de publicar o fim, e também quando o kit foi
    /// gravado por um trabalho cancelado tarde demais.
    fn finish(&self, job: u64, outcome: Result<KitSummary, KitFailure>) {
        if touched_the_index(&outcome) {
            self.reread();
        }
        let finished = lock(&self.jobs)
            .current
            .take_if(|current| current.id == job);
        if finished.is_some() {
            self.publish(ended(outcome));
        }
    }
}

/// Pasta na raiz de um disco não tem nome; o plano a chama de "Kit".
fn kit_name_of(folder_name: String) -> String {
    if folder_name.is_empty() {
        return "Kit".to_owned();
    }
    folder_name
}

fn touched_the_index(outcome: &Result<KitSummary, KitFailure>) -> bool {
    matches!(
        outcome,
        Ok(_) | Err(KitFailure::Import(KitImportError::Index(_)))
    )
}

fn ended(outcome: Result<KitSummary, KitFailure>) -> KitImportStatus {
    match outcome {
        Ok(summary) => KitImportStatus::Done(summary),
        Err(KitFailure::Import(KitImportError::Cancelled)) => KitImportStatus::Idle,
        Err(failure) => KitImportStatus::Failed(failure),
    }
}

/// Cria os estados dos kits e o [`KitDriver`], põe os quatro no contexto
/// (`Signal<KitImportStatus>`, `Signal<KitCatalog>`, `Signal<KitRevision>`,
/// `KitDriver`) e deixa o driver ouvindo numa tarefa do componente que chamou.
/// É o corpo do `KitHost` do app, e serve aos testes das telas.
///
/// # Examples
///
/// ```
/// use std::sync::Arc;
///
/// use daidalos_app::services::InMemoryKitStore;
/// use daidalos_app::state::{KitCatalog, KitPorts, use_kit_contexts};
/// use dioxus::prelude::*;
///
/// fn host() -> Element {
///     use_kit_contexts(|| KitPorts::in_memory(Arc::new(InMemoryKitStore::default())));
///     let catalog = use_context::<Signal<KitCatalog>>();
///     let count = catalog.read().kits().len();
///     rsx! { "{count} kits" }
/// }
/// # let mut dom = VirtualDom::new(host);
/// # dom.rebuild_in_place();
/// # assert_eq!(dioxus_ssr::render(&dom), "0 kits");
/// ```
pub fn use_kit_contexts(ports: impl FnOnce() -> KitPorts) -> KitDriver {
    let driver = use_hook(|| provided_driver(ports()));
    let listening = driver.clone();
    use_hook(move || {
        spawn(async move { listening.run().await });
    });
    driver
}

fn provided_driver(ports: KitPorts) -> KitDriver {
    let status = provide_context(Signal::new(KitImportStatus::default()));
    let catalog = provide_context(Signal::new(KitCatalog::read(&*ports.kits)));
    let revision = provide_context(Signal::new(KitRevision::default()));
    provide_context(KitDriver::new(ports, status, catalog, revision))
}

#[cfg(test)]
mod tests;
