//! Limite de tentativas de login: 5 por minuto por IP + usuário, em memória
//! (o server roda numa instância só).

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Mutex, PoisonError};

use time::{Duration, OffsetDateTime};

use crate::modules::sessions::SessionsError;

const ATTEMPTS_PER_WINDOW: usize = 5;
const WINDOW: Duration = Duration::seconds(60);

type AttemptLog = HashMap<(IpAddr, String), Vec<OffsetDateTime>>;

/// A tentativa que passou do limite; vira 429 sem dizer quando libera.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RateLimited {
    /// O IP de quem tentou.
    pub ip: IpAddr,
    /// O usuário em minúsculas (a chave do balde).
    pub username: String,
}

impl From<RateLimited> for SessionsError {
    fn from(refused: RateLimited) -> Self {
        Self::RateLimited {
            ip: refused.ip,
            username: refused.username,
        }
    }
}

/// Conta as tentativas de login dos últimos 60 s por IP + usuário (sem diferença de caixa).
///
/// # Examples
///
/// ```
/// use std::net::{IpAddr, Ipv4Addr};
/// use daidalos_server::auth::LoginRateLimiter;
/// use time::OffsetDateTime;
///
/// let limiter = LoginRateLimiter::default();
/// let ip = IpAddr::V4(Ipv4Addr::LOCALHOST);
/// let now = OffsetDateTime::UNIX_EPOCH;
/// for _ in 0..5 {
///     assert!(limiter.check_and_record(ip, "mestre", now).is_ok());
/// }
/// assert!(limiter.check_and_record(ip, "Mestre", now).is_err());
/// ```
#[derive(Debug, Default)]
pub struct LoginRateLimiter {
    attempts: Mutex<AttemptLog>,
}

impl LoginRateLimiter {
    /// Anota a tentativa ou a recusa quando já houve 5 no último minuto. A
    /// recusada não é anotada; os registros com mais de 60 s somem a cada chamada.
    ///
    /// # Errors
    ///
    /// [`RateLimited`] na 6ª tentativa dentro de 60 s.
    pub fn check_and_record(
        &self,
        ip: IpAddr,
        username: &str,
        now: OffsetDateTime,
    ) -> Result<(), RateLimited> {
        let mut attempts = self.attempts.lock().unwrap_or_else(PoisonError::into_inner);
        forget_older_than_window(&mut attempts, now);
        let key = (ip, username.to_lowercase());
        let recent = attempts.get(&key).map_or(0, Vec::len);
        if recent >= ATTEMPTS_PER_WINDOW {
            let (ip, username) = key;
            return Err(RateLimited { ip, username });
        }
        attempts.entry(key).or_default().push(now);
        Ok(())
    }
}

fn forget_older_than_window(attempts: &mut AttemptLog, now: OffsetDateTime) {
    attempts.retain(|_, times| {
        times.retain(|&at| now - at < WINDOW);
        !times.is_empty()
    });
}

#[cfg(test)]
mod tests {
    use std::net::Ipv4Addr;

    use super::*;
    use crate::ports::Clock;
    use crate::test_support::FakeClock;

    const HOME: IpAddr = IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1));
    const AWAY: IpAddr = IpAddr::V4(Ipv4Addr::new(10, 0, 0, 2));

    fn exhaust(limiter: &LoginRateLimiter, clock: &FakeClock) {
        for attempt in 1..=5 {
            let result = limiter.check_and_record(HOME, "mestre", clock.now());
            assert!(result.is_ok(), "attempt {attempt} should pass");
        }
    }

    #[test]
    fn sixth_attempt_in_the_minute_is_refused_with_ip_and_lowercase_name() {
        let limiter = LoginRateLimiter::default();
        let clock = FakeClock::new(OffsetDateTime::UNIX_EPOCH);
        exhaust(&limiter, &clock);

        let refused = limiter.check_and_record(HOME, "Mestre", clock.now());

        assert_eq!(
            refused,
            Err(RateLimited {
                ip: HOME,
                username: "mestre".into()
            })
        );
    }

    #[test]
    fn after_61_seconds_the_bucket_is_free_again() {
        let limiter = LoginRateLimiter::default();
        let clock = FakeClock::new(OffsetDateTime::UNIX_EPOCH);
        exhaust(&limiter, &clock);

        clock.advance(Duration::seconds(61));

        assert!(
            limiter
                .check_and_record(HOME, "mestre", clock.now())
                .is_ok()
        );
    }

    #[test]
    fn at_59_seconds_the_bucket_is_still_full() {
        let limiter = LoginRateLimiter::default();
        let clock = FakeClock::new(OffsetDateTime::UNIX_EPOCH);
        exhaust(&limiter, &clock);

        clock.advance(Duration::seconds(59));

        assert!(
            limiter
                .check_and_record(HOME, "mestre", clock.now())
                .is_err()
        );
    }

    #[test]
    fn names_differing_only_in_case_share_the_bucket() {
        let limiter = LoginRateLimiter::default();
        let now = OffsetDateTime::UNIX_EPOCH;
        for name in ["Mestre", "MESTRE", "mestre", "mEstre", "mestrE"] {
            assert!(limiter.check_and_record(HOME, name, now).is_ok());
        }

        assert!(limiter.check_and_record(HOME, "MeStRe", now).is_err());
    }

    #[test]
    fn another_ip_and_another_name_have_their_own_buckets() {
        let limiter = LoginRateLimiter::default();
        let clock = FakeClock::new(OffsetDateTime::UNIX_EPOCH);
        exhaust(&limiter, &clock);

        assert!(
            limiter
                .check_and_record(AWAY, "mestre", clock.now())
                .is_ok()
        );
        assert!(limiter.check_and_record(HOME, "icaro", clock.now()).is_ok());
    }

    #[test]
    fn old_buckets_are_dropped_from_memory() {
        let limiter = LoginRateLimiter::default();
        let clock = FakeClock::new(OffsetDateTime::UNIX_EPOCH);
        limiter
            .check_and_record(AWAY, "icaro", clock.now())
            .unwrap();

        clock.advance(Duration::seconds(61));
        limiter
            .check_and_record(HOME, "mestre", clock.now())
            .unwrap();

        let attempts = limiter.attempts.lock().unwrap();
        assert_eq!(attempts.len(), 1);
        assert!(attempts.contains_key(&(HOME, "mestre".to_owned())));
    }
}
