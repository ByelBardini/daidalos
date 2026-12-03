//! O expurgo periódico da lixeira: uma tarefa do Tokio que, no boot e a cada
//! intervalo, apaga de vez o que passou de 30 dias, com o "agora" da porta `Clock`.

use std::sync::Arc;
use std::time::Duration;

use tokio::task::JoinHandle;
use tokio::time::MissedTickBehavior;

use super::error::TrashError;
use super::service::{PurgeReport, TrashService};
use crate::ports::Clock;

/// O menor intervalo aceito: o `tokio::time::interval` entra em pânico com zero.
const MIN_PURGE_INTERVAL: Duration = Duration::from_secs(1);

/// Sobe o laço do expurgo: a primeira volta roda já, as outras a cada `every`
/// (volta atrasada é pulada, não acumulada). Uma volta que falha só registra o
/// erro; a próxima tenta de novo.
///
/// # Examples
///
/// ```no_run
/// use std::sync::Arc;
/// use std::time::Duration;
/// use daidalos_server::infrastructure::clock::SystemClock;
/// use daidalos_server::modules::trash::{PgTrashRepository, TrashService, spawn_trash_purge};
///
/// # async fn boot(pool: sqlx::PgPool) {
/// let trash = Arc::new(TrashService::new(Arc::new(PgTrashRepository::new(pool))));
/// let purge = spawn_trash_purge(trash, Arc::new(SystemClock), Duration::from_secs(3600));
/// purge.abort();
/// # }
/// ```
#[must_use = "o laço só para quando o handle é abortado"]
pub fn spawn_trash_purge(
    service: Arc<TrashService>,
    clock: Arc<dyn Clock>,
    every: Duration,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut ticks = tokio::time::interval(every.max(MIN_PURGE_INTERVAL));
        ticks.set_missed_tick_behavior(MissedTickBehavior::Skip);
        loop {
            ticks.tick().await;
            purge_round(&service, clock.as_ref()).await;
        }
    })
}

async fn purge_round(service: &TrashService, clock: &dyn Clock) {
    match service.purge_expired(clock.now()).await {
        Ok(report) if report.is_empty() => {}
        Ok(report) => log_purged(report),
        Err(error) => log_round_failure(&error),
    }
}

// O log mora em funções próprias: a expansão do `tracing` estoura o
// `cognitive_complexity` de quem também tem `match`.
fn log_purged(report: PurgeReport) {
    tracing::info!(
        maps = report.maps,
        folders = report.folders,
        "purged expired trash items"
    );
}

fn log_round_failure(error: &TrashError) {
    tracing::error!(%error, "the trash purge round failed, retrying on the next one");
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use daidalos_api::trash::TrashKind;
    use time::OffsetDateTime;
    use time::macros::datetime;
    use uuid::Uuid;

    use super::*;
    use crate::modules::trash::{
        ExpiredTrashItem, RestoreTarget, TRASH_RETENTION, TrashEntry, TrashRepository,
        TrashRepositoryFuture,
    };
    use crate::test_support::FakeClock;

    const NOW: OffsetDateTime = datetime!(2027-01-01 00:00 UTC);
    const HOUR: Duration = Duration::from_secs(3600);

    /// Só anota o `cutoff` de cada volta; a lixeira está sempre vazia.
    #[derive(Default)]
    struct CountingTrashRepository {
        cutoffs: Mutex<Vec<OffsetDateTime>>,
    }

    impl CountingTrashRepository {
        fn cutoffs(&self) -> Vec<OffsetDateTime> {
            self.cutoffs.lock().unwrap().clone()
        }
    }

    impl TrashRepository for CountingTrashRepository {
        fn list(&self, _: Uuid) -> TrashRepositoryFuture<'_, Vec<TrashEntry>> {
            Box::pin(async { Ok(Vec::new()) })
        }

        fn restore(
            &self,
            _: Uuid,
            _: TrashKind,
            _: Uuid,
        ) -> TrashRepositoryFuture<'_, Option<RestoreTarget>> {
            Box::pin(async { Ok(None) })
        }

        fn purge(&self, _: Uuid, _: TrashKind, _: Uuid) -> TrashRepositoryFuture<'_, bool> {
            Box::pin(async { Ok(false) })
        }

        fn empty(&self, _: Uuid) -> TrashRepositoryFuture<'_, ()> {
            Box::pin(async { Ok(()) })
        }

        fn expired_roots(
            &self,
            cutoff: OffsetDateTime,
        ) -> TrashRepositoryFuture<'_, Vec<ExpiredTrashItem>> {
            self.cutoffs.lock().unwrap().push(cutoff);
            Box::pin(async { Ok(Vec::new()) })
        }
    }

    /// Deixa a tarefa do expurgo rodar até parar no próximo tique.
    async fn settle() {
        for _ in 0..8 {
            tokio::task::yield_now().await;
        }
    }

    #[tokio::test(start_paused = true)]
    async fn the_loop_runs_at_boot_and_then_every_interval() {
        let repository = Arc::new(CountingTrashRepository::default());
        let service = Arc::new(TrashService::new(repository.clone()));
        let purge = spawn_trash_purge(service, Arc::new(FakeClock::new(NOW)), HOUR);

        settle().await;
        assert_eq!(repository.cutoffs().len(), 1, "a volta do boot");
        tokio::time::advance(Duration::from_secs(3599)).await;
        settle().await;
        assert_eq!(repository.cutoffs().len(), 1, "antes do intervalo");
        tokio::time::advance(Duration::from_secs(1)).await;
        settle().await;
        assert_eq!(repository.cutoffs().len(), 2, "depois do intervalo");
        purge.abort();
    }

    #[tokio::test(start_paused = true)]
    async fn the_loop_reads_now_from_the_clock() {
        let repository = Arc::new(CountingTrashRepository::default());
        let service = Arc::new(TrashService::new(repository.clone()));
        let purge = spawn_trash_purge(service, Arc::new(FakeClock::new(NOW)), HOUR);

        settle().await;
        purge.abort();

        assert_eq!(repository.cutoffs(), [NOW - TRASH_RETENTION]);
    }

    #[tokio::test(start_paused = true)]
    async fn a_zero_interval_does_not_panic() {
        let repository = Arc::new(CountingTrashRepository::default());
        let service = Arc::new(TrashService::new(repository.clone()));
        let purge = spawn_trash_purge(service, Arc::new(FakeClock::new(NOW)), Duration::ZERO);

        settle().await;
        assert!(!purge.is_finished(), "a tarefa morreu com intervalo zero");
        purge.abort();

        assert_eq!(repository.cutoffs().len(), 1);
    }
}
