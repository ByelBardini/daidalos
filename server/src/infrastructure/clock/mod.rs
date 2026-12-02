//! O relógio do sistema.

use time::OffsetDateTime;

use crate::ports::Clock;

/// [`Clock`] que lê o relógio do sistema, em UTC.
///
/// # Examples
///
/// ```
/// use daidalos_server::infrastructure::SystemClock;
/// use daidalos_server::ports::Clock;
///
/// assert!(SystemClock.now().year() >= 2026);
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> OffsetDateTime {
        OffsetDateTime::now_utc()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn now_falls_between_two_system_readings() {
        let before = OffsetDateTime::now_utc();

        let now = SystemClock.now();

        let after = OffsetDateTime::now_utc();
        assert!(
            before <= now && now <= after,
            "{before} <= {now} <= {after}"
        );
    }
}
