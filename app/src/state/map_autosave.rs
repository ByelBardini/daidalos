//! O autosave do mapa, puro: quando salvar, que revisão e com que
//! `doc_version`, e o que cada resposta do repositório faz. O relógio vem por
//! parâmetro; quem grava é o [`MapSaveDriver`](super::MapSaveDriver).

use std::time::Duration;

use tokio::time::Instant;

use crate::services::LibraryFailure;

/// Quanto o autosave espera depois da última mudança.
pub const SAVE_DELAY: Duration = Duration::from_secs(2);

/// As esperas antes de tentar de novo, da primeira falha em diante; a última
/// é o teto.
const RETRY_DELAYS: [Duration; 3] = [
    Duration::from_secs(5),
    Duration::from_secs(15),
    Duration::from_secs(30),
];

/// Por que o autosave parou de vez.
///
/// # Examples
///
/// ```
/// use daidalos_app::state::StopReason;
///
/// assert_ne!(StopReason::Conflict, StopReason::Gone);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopReason {
    /// O mapa mudou em outro lugar: salvar apagaria o que foi feito lá.
    Conflict,
    /// O mapa sumiu: apagado ou na lixeira.
    Gone,
}

/// A próxima tentativa depois de uma falha: quando e depois de quanto tempo.
///
/// # Examples
///
/// ```
/// use std::time::Duration;
/// use daidalos_app::state::RetryPlan;
/// use tokio::time::Instant;
///
/// let at = Instant::now();
/// let plan = RetryPlan { at, after: Duration::from_secs(5) };
/// assert_eq!(plan.after.as_secs(), 5);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetryPlan {
    /// O instante da tentativa.
    pub at: Instant,
    /// A espera que levou até ele (o "Tentamos de novo em <n> s").
    pub after: Duration,
}

/// O estado do salvamento que a barra de título e o aviso mostram.
///
/// # Examples
///
/// ```
/// use daidalos_app::state::{MapAutosave, SaveStatus};
///
/// assert_eq!(MapAutosave::new(1, 0).status(), SaveStatus::Saved);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveStatus {
    /// Tudo o que foi editado está gravado.
    Saved,
    /// Há mudança esperando o prazo.
    Pending,
    /// Um salvamento está a caminho.
    Saving,
    /// O último salvamento falhou; `retry` é a próxima tentativa sozinha.
    Failed {
        /// A próxima tentativa.
        retry: RetryPlan,
    },
    /// O autosave parou; a edição trava.
    Stopped(StopReason),
}

/// Um salvamento a fazer: a revisão do [`MapEditing`](crate::editor::map_editing::MapEditing)
/// e o `doc_version` que o repositório espera.
///
/// # Examples
///
/// ```
/// use daidalos_app::state::SaveJob;
///
/// let job = SaveJob { revision: 2, doc_version: 4 };
/// assert_eq!(job.doc_version, 4);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SaveJob {
    /// A revisão salva.
    pub revision: u64,
    /// O `doc_version` enviado.
    pub doc_version: u64,
}

/// O autosave de um mapa aberto: 2 s depois da última mudança salva a revisão
/// mais nova; quando gravar falha tenta de novo em 5, 15 e 30 s (teto 30, zera
/// quando salva); conflito e sumiço param de vez.
///
/// # Examples
///
/// ```
/// use std::time::Duration;
/// use daidalos_app::state::{MapAutosave, SaveJob, SaveStatus};
/// use tokio::time::Instant;
///
/// let start = Instant::now();
/// let mut autosave = MapAutosave::new(3, 0);
/// autosave.edited(1, start);
/// assert_eq!(autosave.due(start), None);
/// let job = autosave.due(start + Duration::from_secs(2));
/// assert_eq!(job, Some(SaveJob { revision: 1, doc_version: 3 }));
/// autosave.saved(SaveJob { revision: 1, doc_version: 3 }, 4, start);
/// assert_eq!(autosave.status(), SaveStatus::Saved);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapAutosave {
    doc_version: u64,
    saved_revision: u64,
    latest_revision: u64,
    due_at: Option<Instant>,
    in_flight: Option<SaveJob>,
    failures: usize,
    stopped: Option<StopReason>,
}

impl MapAutosave {
    /// O mapa como está gravado: `doc_version` dele e a `revision` do
    /// documento aberto, já salva.
    ///
    /// # Examples
    ///
    /// Ver [`MapAutosave`].
    #[must_use]
    pub const fn new(doc_version: u64, revision: u64) -> Self {
        Self {
            doc_version,
            saved_revision: revision,
            latest_revision: revision,
            due_at: None,
            in_flight: None,
            failures: 0,
            stopped: None,
        }
    }

    /// O estado para a barra e o aviso.
    ///
    /// # Examples
    ///
    /// Ver [`MapAutosave`].
    #[must_use]
    pub fn status(&self) -> SaveStatus {
        if let Some(reason) = self.stopped {
            return SaveStatus::Stopped(reason);
        }
        if self.in_flight.is_some() {
            return SaveStatus::Saving;
        }
        if let Some(at) = self.due_at.filter(|_| self.is_retrying()) {
            let after = self.retry_delay();
            return SaveStatus::Failed {
                retry: RetryPlan { at, after },
            };
        }
        if self.has_unsaved() {
            SaveStatus::Pending
        } else {
            SaveStatus::Saved
        }
    }

    /// O `doc_version` gravado.
    ///
    /// # Examples
    ///
    /// Ver [`MapAutosave`].
    #[must_use]
    pub const fn doc_version(&self) -> u64 {
        self.doc_version
    }

    /// A revisão mais nova que o autosave conhece.
    ///
    /// # Examples
    ///
    /// Ver [`MapAutosave`].
    #[must_use]
    pub const fn latest_revision(&self) -> u64 {
        self.latest_revision
    }

    /// Quando o próximo salvamento vence; `None` sem nada a salvar ou parado.
    ///
    /// # Examples
    ///
    /// Ver [`MapAutosave`].
    #[must_use]
    pub const fn due_at(&self) -> Option<Instant> {
        if self.stopped.is_some() || self.in_flight.is_some() {
            return None;
        }
        self.due_at
    }

    /// O documento mudou para `revision` em `now`: o prazo vai a `now + 2 s`.
    /// Com uma nova tentativa marcada, ela fica como está; parado, nada muda.
    ///
    /// # Examples
    ///
    /// Ver [`MapAutosave`].
    pub fn edited(&mut self, revision: u64, now: Instant) {
        if self.stopped.is_some() || revision <= self.latest_revision {
            return;
        }
        self.latest_revision = revision;
        if self.is_retrying() {
            return;
        }
        self.due_at = Some(now + SAVE_DELAY);
    }

    /// O salvamento que venceu em `now`, já marcado como a caminho; `None`
    /// antes do prazo, com um salvamento a caminho, sem mudança ou parado.
    ///
    /// # Examples
    ///
    /// Ver [`MapAutosave`].
    pub fn due(&mut self, now: Instant) -> Option<SaveJob> {
        let due_at = self.due_at()?;
        if now < due_at || !self.has_unsaved() {
            return None;
        }
        let job = SaveJob {
            revision: self.latest_revision,
            doc_version: self.doc_version,
        };
        self.due_at = None;
        self.in_flight = Some(job);
        Some(job)
    }

    /// `job` foi gravado e a versão passou a `doc_version`: zera as falhas; uma
    /// revisão mais nova que a do `job` continua esperando (o prazo dela, ou
    /// `now` se não tiver).
    ///
    /// # Examples
    ///
    /// Ver [`MapAutosave`].
    pub fn saved(&mut self, job: SaveJob, doc_version: u64, now: Instant) {
        self.in_flight = None;
        self.doc_version = doc_version;
        self.saved_revision = self.saved_revision.max(job.revision);
        self.failures = 0;
        if self.has_unsaved() && self.due_at.is_none() {
            self.due_at = Some(now);
        }
    }

    /// O salvamento de `job` falhou com `failure` em `now`.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::services::LibraryFailure;
    /// use daidalos_app::state::{MapAutosave, SaveStatus, StopReason};
    /// use tokio::time::Instant;
    ///
    /// let now = Instant::now();
    /// let mut autosave = MapAutosave::new(3, 0);
    /// autosave.edited(1, now);
    /// autosave.retry_now(now);
    /// let job = autosave.due(now).expect("due now");
    /// autosave.failed(job, &LibraryFailure::VersionConflict, now);
    /// assert_eq!(autosave.status(), SaveStatus::Stopped(StopReason::Conflict));
    /// ```
    pub fn failed(&mut self, job: SaveJob, failure: &LibraryFailure, now: Instant) {
        if self.in_flight == Some(job) {
            self.in_flight = None;
        }
        match failure {
            LibraryFailure::VersionConflict => self.stopped = Some(StopReason::Conflict),
            LibraryFailure::NotFound => self.stopped = Some(StopReason::Gone),
            _ => self.fail_with_retry(now),
        }
    }

    /// "Tentar agora": o prazo vira `now` (com mudança a salvar e sem parar).
    ///
    /// # Examples
    ///
    /// Ver [`MapAutosave::failed`].
    pub fn retry_now(&mut self, now: Instant) {
        if self.stopped.is_none() && self.has_unsaved() {
            self.due_at = Some(now);
        }
    }

    /// Tudo o que foi editado está gravado (parado sem mudança nova também
    /// conta): sair não perde nada.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::state::MapAutosave;
    /// use tokio::time::Instant;
    ///
    /// let mut autosave = MapAutosave::new(1, 0);
    /// assert!(autosave.is_clean());
    /// autosave.edited(1, Instant::now());
    /// assert!(!autosave.is_clean());
    /// ```
    #[must_use]
    pub const fn is_clean(&self) -> bool {
        !self.has_unsaved() && self.in_flight.is_none()
    }

    const fn has_unsaved(&self) -> bool {
        self.latest_revision > self.saved_revision
    }

    const fn is_retrying(&self) -> bool {
        self.failures > 0
    }

    fn retry_delay(&self) -> Duration {
        let index = self.failures.saturating_sub(1).min(RETRY_DELAYS.len() - 1);
        RETRY_DELAYS[index]
    }

    fn fail_with_retry(&mut self, now: Instant) {
        self.failures = self.failures.saturating_add(1);
        self.due_at = Some(now + self.retry_delay());
    }
}

#[cfg(test)]
mod tests;
