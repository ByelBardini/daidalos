//! O "agora" do app atrás de uma porta, para a data relativa ser testável. O
//! fuso local vem do crate `time`, só aqui.

use std::time::{SystemTime, UNIX_EPOCH};

use daidalos_api::library::UnixMillis;

use crate::i18n::relative_time::UtcOffset;

/// Lê o instante atual e o fuso local; o fake é o `FixedWallClock` dos testes.
///
/// # Examples
///
/// ```
/// use std::sync::Arc;
/// use daidalos_app::services::{SystemWallClock, WallClock};
///
/// let clock: Arc<dyn WallClock> = Arc::new(SystemWallClock);
/// assert!(clock.now().get() > 0);
/// assert!(clock.offset().minutes().abs() <= 840);
/// ```
pub trait WallClock: Send + Sync {
    /// Milissegundos desde a época Unix.
    fn now(&self) -> UnixMillis;
    /// O fuso local agora (muda com o horário de verão, então é relido).
    fn offset(&self) -> UtcOffset;
}

/// [`WallClock`] do sistema: o único lugar do app que lê o `SystemTime` e o
/// fuso da máquina.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::{SystemWallClock, WallClock};
///
/// let before = SystemWallClock.now();
/// assert!(SystemWallClock.now() >= before);
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemWallClock;

impl WallClock for SystemWallClock {
    fn now(&self) -> UnixMillis {
        let since_epoch = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| elapsed.as_millis())
            .unwrap_or_default();
        UnixMillis::new(i64::try_from(since_epoch).unwrap_or(i64::MAX))
    }

    fn offset(&self) -> UtcOffset {
        match time::UtcOffset::current_local_offset() {
            Ok(local) => offset_from(local),
            Err(error) => {
                // Sem o fuso, as datas saem em UTC: "ontem" pode errar de dia.
                tracing::warn!(%error, "local UTC offset unreadable, using UTC");
                UtcOffset::UTC
            }
        }
    }
}

/// O fuso do `time` no tipo do app; fora de ±14 h (não existe) cai em UTC.
fn offset_from(local: time::UtcOffset) -> UtcOffset {
    UtcOffset::from_minutes(local.whole_minutes()).unwrap_or_else(|error| {
        tracing::warn!(%error, "local UTC offset out of range, using UTC");
        UtcOffset::UTC
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // 2026-01-01T00:00:00Z: o relógio da máquina de teste está depois disso.
    const START_OF_2026: i64 = 1_767_225_600_000;

    #[test]
    fn system_clock_reads_the_current_unix_millis() {
        let now = SystemWallClock.now().get();
        assert!(now > START_OF_2026, "got {now}");
    }

    #[test]
    fn system_clock_reads_an_offset_within_fourteen_hours() {
        let minutes = SystemWallClock.offset().minutes();
        assert!(minutes.abs() <= 840, "got {minutes}");
    }

    #[test]
    fn the_time_offset_keeps_its_minutes() {
        let brasilia = time::UtcOffset::from_hms(-3, 0, 0).unwrap();
        assert_eq!(offset_from(brasilia).minutes(), -180);
        let kathmandu = time::UtcOffset::from_hms(5, 45, 0).unwrap();
        assert_eq!(offset_from(kathmandu).minutes(), 345);
    }

    #[test]
    fn an_offset_beyond_fourteen_hours_falls_back_to_utc() {
        let impossible = time::UtcOffset::from_hms(15, 0, 0).unwrap();
        assert_eq!(offset_from(impossible), UtcOffset::UTC);
    }
}
