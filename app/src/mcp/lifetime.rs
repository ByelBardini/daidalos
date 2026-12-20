//! Até quando o servidor fica de pé além do cliente.
//!
//! O MCP em execução prende o `.exe`; o instalador pede a saída gravando
//! `mcp.stop` na pasta do app (`app/installer/app-closed.nsh`).

use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use daidalos_api::library::UnixMillis;

use super::McpPorts;

const STOP_FILE: &str = "mcp.stop";
const POLL_EVERY: Duration = Duration::from_millis(500);
const LEFTOVER_AFTER_MS: u64 = 120_000;

/// Termina quando o instalador pede que o processo saia.
pub(super) async fn stop_requested(ports: &McpPorts) {
    let file = ports.app_dir.join(STOP_FILE);
    if !asked_before_start(&file, ports.clock.now()) {
        appears(&file).await;
    }
    tracing::info!(file = %file.display(), "stop requested by the installer");
}

async fn appears(file: &Path) {
    while !file.exists() {
        tokio::time::sleep(POLL_EVERY).await;
    }
}

/// Um pedido recente vale; o antigo é sobra de instalação interrompida e é apagado.
fn asked_before_start(file: &Path, now: UnixMillis) -> bool {
    let Ok(metadata) = std::fs::metadata(file) else {
        return false;
    };
    // Sem data de escrita, obedecer é o erro menor: o instalador pode estar esperando.
    if metadata.modified().map_or(true, |at| is_recent(at, now)) {
        return true;
    }
    if let Err(error) = std::fs::remove_file(file) {
        tracing::warn!(%error, file = %file.display(), "leftover stop file not removed");
    }
    false
}

fn is_recent(written: SystemTime, now: UnixMillis) -> bool {
    let since_epoch = written.duration_since(UNIX_EPOCH).unwrap_or_default();
    let written_ms = i64::try_from(since_epoch.as_millis()).unwrap_or(i64::MAX);
    now.get().abs_diff(written_ms) < LEFTOVER_AFTER_MS
}

#[cfg(test)]
mod tests {
    use std::fs::File;
    use std::time::{Duration, UNIX_EPOCH};

    use super::*;
    use crate::mcp::test_support::TestMcp;
    use crate::services::WallClock;

    const SECOND: Duration = Duration::from_secs(1);

    fn stop_file(mcp: &TestMcp) -> std::path::PathBuf {
        mcp.ports.app_dir.join("mcp.stop")
    }

    /// Grava o pedido com a idade dada em relação ao relógio parado do teste.
    fn ask_to_stop(mcp: &TestMcp, age: Duration) {
        std::fs::create_dir_all(&mcp.ports.app_dir).unwrap();
        let now = u64::try_from(mcp.clock.now().get()).unwrap();
        let written = UNIX_EPOCH + Duration::from_millis(now) - age;
        let file = File::create(stop_file(mcp)).unwrap();
        file.set_modified(written).unwrap();
    }

    async fn stops_within(mcp: &TestMcp, wait: Duration) -> bool {
        tokio::time::timeout(wait, stop_requested(&mcp.ports))
            .await
            .is_ok()
    }

    /// Abre o banco antes de parar o relógio do tokio.
    async fn paused() -> TestMcp {
        let mcp = TestMcp::new().await;
        tokio::time::pause();
        mcp
    }

    #[tokio::test]
    async fn a_request_younger_than_two_minutes_stops_the_server_at_start() {
        let mcp = paused().await;
        for age in [Duration::ZERO, 119 * SECOND] {
            ask_to_stop(&mcp, age);
            assert!(stops_within(&mcp, Duration::ZERO).await, "age {age:?}");
            assert!(stop_file(&mcp).exists(), "the installer deletes it");
        }
    }

    #[tokio::test]
    async fn a_leftover_of_two_minutes_or_more_is_deleted_and_the_server_stays() {
        let mcp = paused().await;
        for age in [120 * SECOND, 600 * SECOND] {
            ask_to_stop(&mcp, age);
            assert!(!stops_within(&mcp, 5 * SECOND).await, "age {age:?}");
            assert!(!stop_file(&mcp).exists(), "age {age:?}");
        }
    }

    #[tokio::test]
    async fn without_a_request_the_server_stays() {
        let mcp = paused().await;
        assert!(!stops_within(&mcp, 600 * SECOND).await);
    }

    #[tokio::test]
    async fn a_request_written_while_running_stops_within_half_a_second() {
        let mcp = paused().await;
        let waiting = stop_requested(&mcp.ports);
        tokio::pin!(waiting);
        assert!(
            tokio::time::timeout(5 * SECOND, &mut waiting)
                .await
                .is_err()
        );
        ask_to_stop(&mcp, Duration::ZERO);
        let limit = Duration::from_millis(501);
        assert!(tokio::time::timeout(limit, waiting).await.is_ok());
    }

    #[test]
    fn the_installer_writes_the_file_the_server_watches() {
        let script = include_str!("../../installer/app-closed.nsh");
        let watched = format!(r"$PROFILE\.daidalos\{STOP_FILE}");
        assert!(script.contains(&watched), "expected {watched}");
    }
}
