//! Fakes das portas públicas para os testes de integração (os de `src/test_support.rs`
//! são `#[cfg(test)]` e não chegam aqui).

use std::sync::{Mutex, PoisonError};

use daidalos_server::ports::Clock;
use time::{Duration, OffsetDateTime};

/// Relógio parado numa hora fixa, que só anda com [`FakeClock::advance`].
pub(crate) struct FakeClock {
    now: Mutex<OffsetDateTime>,
}

impl FakeClock {
    pub(crate) fn new(at: OffsetDateTime) -> Self {
        Self {
            now: Mutex::new(at),
        }
    }

    pub(crate) fn advance(&self, by: Duration) {
        let mut now = self.now.lock().unwrap_or_else(PoisonError::into_inner);
        *now += by;
    }
}

impl Clock for FakeClock {
    fn now(&self) -> OffsetDateTime {
        *self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
