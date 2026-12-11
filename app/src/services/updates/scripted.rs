//! O fake da porta de atualização, público para os testes das telas e para
//! ver os estados no app sem uma release de verdade.

use std::collections::VecDeque;
use std::sync::{Mutex, PoisonError};

use tokio::sync::mpsc::UnboundedSender;

use super::{DownloadChunk, UpdateFailure, UpdateFuture, UpdateSource, UpdateVersion};

type Download = (Vec<DownloadChunk>, Result<Vec<u8>, UpdateFailure>);

#[derive(Debug, Default)]
struct Script {
    checks: VecDeque<Result<Option<UpdateVersion>, UpdateFailure>>,
    downloads: VecDeque<Download>,
    installs: VecDeque<Result<(), UpdateFailure>>,
    checked: usize,
    installed: Vec<Vec<u8>>,
}

/// [`UpdateSource`] de respostas em fila. Sem resposta na fila: o `check` não
/// acha nada e o `download` e o `install` respondem `NothingFound`.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::ScriptedUpdateSource;
///
/// let source = ScriptedUpdateSource::default().announcing("0.2.0");
/// assert_eq!(source.checked(), 0);
/// ```
#[derive(Debug, Default)]
pub struct ScriptedUpdateSource {
    script: Mutex<Script>,
}

impl ScriptedUpdateSource {
    /// A próxima checagem acha `version`.
    ///
    /// # Examples
    ///
    /// Ver [`ScriptedUpdateSource`].
    #[must_use]
    pub fn announcing(self, version: &str) -> Self {
        let found = Ok(Some(UpdateVersion::new(version)));
        self.script().checks.push_back(found);
        self
    }

    /// A próxima checagem falha, como sem internet.
    ///
    /// # Examples
    ///
    /// Ver [`ScriptedUpdateSource`].
    #[must_use]
    pub fn failing_check(self) -> Self {
        let failure = UpdateFailure::Check("offline".to_owned());
        self.script().checks.push_back(Err(failure));
        self
    }

    /// O próximo download manda `chunks` e entrega `package`.
    ///
    /// # Examples
    ///
    /// Ver [`ScriptedUpdateSource`].
    #[must_use]
    pub fn delivering(self, chunks: &[DownloadChunk], package: &[u8]) -> Self {
        let download = (chunks.to_vec(), Ok(package.to_vec()));
        self.script().downloads.push_back(download);
        self
    }

    /// O próximo download manda `chunks` e falha com `reason`.
    ///
    /// # Examples
    ///
    /// Ver [`ScriptedUpdateSource`].
    #[must_use]
    pub fn failing_download(self, chunks: &[DownloadChunk], reason: &str) -> Self {
        let failure = UpdateFailure::Download(reason.to_owned());
        let download = (chunks.to_vec(), Err(failure));
        self.script().downloads.push_back(download);
        self
    }

    /// A próxima instalação responde sem encerrar o processo.
    ///
    /// # Examples
    ///
    /// Ver [`ScriptedUpdateSource`].
    #[must_use]
    pub fn installing(self) -> Self {
        self.script().installs.push_back(Ok(()));
        self
    }

    /// A próxima instalação falha.
    ///
    /// # Examples
    ///
    /// Ver [`ScriptedUpdateSource`].
    #[must_use]
    pub fn failing_install(self) -> Self {
        let failure = UpdateFailure::Install("installer did not start".to_owned());
        self.script().installs.push_back(Err(failure));
        self
    }

    /// Quantas checagens foram pedidas.
    ///
    /// # Examples
    ///
    /// Ver [`ScriptedUpdateSource`].
    #[must_use]
    pub fn checked(&self) -> usize {
        self.script().checked
    }

    /// Os instaladores mandados para o `install`, na ordem.
    ///
    /// # Examples
    ///
    /// Ver [`ScriptedUpdateSource`].
    #[must_use]
    pub fn installed(&self) -> Vec<Vec<u8>> {
        self.script().installed.clone()
    }

    fn script(&self) -> std::sync::MutexGuard<'_, Script> {
        self.script.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl UpdateSource for ScriptedUpdateSource {
    fn check(&self) -> UpdateFuture<'_, Option<UpdateVersion>> {
        let mut script = self.script();
        script.checked += 1;
        let answer = script.checks.pop_front().unwrap_or(Ok(None));
        Box::pin(async move { answer })
    }

    fn download(&self, chunks: UnboundedSender<DownloadChunk>) -> UpdateFuture<'_, Vec<u8>> {
        let next = self.script().downloads.pop_front();
        let (sent, answer) = next.unwrap_or((Vec::new(), Err(UpdateFailure::NothingFound)));
        Box::pin(async move {
            for chunk in sent {
                // Sem quem ouça o progresso, o download segue.
                let _ = chunks.send(chunk);
            }
            answer
        })
    }

    fn install(&self, package: Vec<u8>) -> UpdateFuture<'_, ()> {
        let mut script = self.script();
        script.installed.push(package);
        let answer = script
            .installs
            .pop_front()
            .unwrap_or(Err(UpdateFailure::NothingFound));
        Box::pin(async move { answer })
    }
}

#[cfg(test)]
mod tests {
    use tokio::sync::mpsc::unbounded_channel;

    use super::*;

    #[tokio::test]
    async fn queued_answers_come_in_order_and_calls_are_recorded() {
        let chunk = DownloadChunk {
            bytes: 3,
            total: Some(3),
        };
        let source = ScriptedUpdateSource::default()
            .failing_check()
            .announcing("0.2.0")
            .delivering(&[chunk], b"exe")
            .installing();
        assert!(source.check().await.is_err());
        assert_eq!(source.check().await, Ok(Some(UpdateVersion::new("0.2.0"))));
        let (sender, mut receiver) = unbounded_channel();
        let package = source.download(sender).await.unwrap();
        assert_eq!(receiver.recv().await, Some(chunk));
        assert_eq!(source.install(package).await, Ok(()));
        assert_eq!(source.installed(), vec![b"exe".to_vec()]);
        assert_eq!(source.checked(), 2);
    }

    #[tokio::test]
    async fn empty_queues_find_nothing() {
        let source = ScriptedUpdateSource::default();
        assert_eq!(source.check().await, Ok(None));
        let (sender, _receiver) = unbounded_channel();
        assert_eq!(
            source.download(sender).await,
            Err(UpdateFailure::NothingFound)
        );
        assert_eq!(
            source.install(Vec::new()).await,
            Err(UpdateFailure::NothingFound)
        );
    }
}
