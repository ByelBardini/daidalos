//! A sessão e o prazo dela: quando vence e quando renova. Puro: o "agora" vem por parâmetro.

use time::{Duration, OffsetDateTime};
use uuid::Uuid;

/// O prazo deslizante da sessão, escolhido pela caixa "Manter conectado".
///
/// # Examples
///
/// ```
/// use daidalos_server::modules::sessions::SessionTerm;
///
/// assert_eq!(SessionTerm::from_remember(true), SessionTerm::Persistent);
/// assert_eq!(SessionTerm::Transient.duration(), time::Duration::hours(12));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionTerm {
    /// "Manter conectado" marcado: 30 dias.
    Persistent,
    /// Desmarcado: 12 h.
    Transient,
}

impl SessionTerm {
    /// O prazo pela caixa "Manter conectado".
    #[must_use]
    pub fn from_remember(remember: bool) -> Self {
        if remember {
            return Self::Persistent;
        }
        Self::Transient
    }

    /// Quanto a sessão dura a partir do início ou da última renovação.
    #[must_use]
    pub fn duration(self) -> Duration {
        match self {
            Self::Persistent => Duration::days(30),
            Self::Transient => Duration::hours(12),
        }
    }

    /// Se é a sessão do "Manter conectado" (a coluna `sessions.persistent`).
    #[must_use]
    pub fn is_persistent(self) -> bool {
        self == Self::Persistent
    }
}

/// Uma sessão aberta pelo login.
///
/// # Examples
///
/// ```
/// use daidalos_server::modules::sessions::{Session, SessionTerm};
/// use time::macros::datetime;
/// use uuid::Uuid;
///
/// let now = datetime!(2026-12-01 00:00 UTC);
/// let session = Session::started_at(Uuid::nil(), Uuid::nil(), now, SessionTerm::Transient);
/// assert_eq!(session.expires_at, datetime!(2026-12-01 12:00 UTC));
/// assert!(!session.is_expired_at(now));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    /// Id da sessão (UUID v7).
    pub id: Uuid,
    /// Dono da sessão.
    pub user_id: Uuid,
    /// Instante em que deixa de valer.
    pub expires_at: OffsetDateTime,
    /// O prazo deslizante.
    pub term: SessionTerm,
}

impl Session {
    /// A sessão que começa agora e vence ao fim do prazo.
    #[must_use]
    pub fn started_at(id: Uuid, user_id: Uuid, now: OffsetDateTime, term: SessionTerm) -> Self {
        Self {
            id,
            user_id,
            expires_at: now + term.duration(),
            term,
        }
    }

    /// Vencida a partir do instante exato do `expires_at`.
    #[must_use]
    pub fn is_expired_at(&self, now: OffsetDateTime) -> bool {
        now >= self.expires_at
    }

    /// O novo `expires_at` quando falta menos da metade do prazo; `None` enquanto falta mais.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_server::modules::sessions::{Session, SessionTerm};
    /// use time::macros::datetime;
    /// use uuid::Uuid;
    ///
    /// let start = datetime!(2026-12-01 00:00 UTC);
    /// let session = Session::started_at(Uuid::nil(), Uuid::nil(), start, SessionTerm::Transient);
    /// assert_eq!(session.renewal_at(datetime!(2026-12-01 01:00 UTC)), None);
    /// assert_eq!(
    ///     session.renewal_at(datetime!(2026-12-01 07:00 UTC)),
    ///     Some(datetime!(2026-12-01 19:00 UTC))
    /// );
    /// ```
    #[must_use]
    pub fn renewal_at(&self, now: OffsetDateTime) -> Option<OffsetDateTime> {
        let duration = self.term.duration();
        let remaining = self.expires_at - now;
        (remaining < duration / 2).then(|| now + duration)
    }
}

#[cfg(test)]
mod tests {
    use time::macros::datetime;

    use super::*;

    fn session_from(start: OffsetDateTime, term: SessionTerm) -> Session {
        Session::started_at(Uuid::from_u128(1), Uuid::from_u128(2), start, term)
    }

    const START: OffsetDateTime = datetime!(2026-12-01 00:00 UTC);

    #[test]
    fn remember_picks_the_term() {
        assert_eq!(SessionTerm::from_remember(true), SessionTerm::Persistent);
        assert_eq!(SessionTerm::from_remember(false), SessionTerm::Transient);
        assert!(SessionTerm::Persistent.is_persistent());
        assert!(!SessionTerm::Transient.is_persistent());
    }

    #[test]
    fn persistent_session_expires_after_thirty_days() {
        let session = session_from(START, SessionTerm::Persistent);

        assert_eq!(session.expires_at, datetime!(2026-12-31 00:00 UTC));
        assert_eq!(session.id, Uuid::from_u128(1));
        assert_eq!(session.user_id, Uuid::from_u128(2));
    }

    #[test]
    fn transient_session_expires_after_twelve_hours() {
        let session = session_from(START, SessionTerm::Transient);

        assert_eq!(session.expires_at, datetime!(2026-12-01 12:00 UTC));
    }

    #[test]
    fn session_expires_at_the_exact_instant() {
        let session = session_from(START, SessionTerm::Transient);

        assert!(!session.is_expired_at(datetime!(2026-12-01 11:59:59 UTC)));
        assert!(session.is_expired_at(datetime!(2026-12-01 12:00 UTC)));
    }

    #[test]
    fn persistent_session_does_not_renew_while_more_than_half_remains() {
        let session = session_from(START, SessionTerm::Persistent);

        assert_eq!(session.renewal_at(datetime!(2026-12-15 23:59 UTC)), None);
        assert_eq!(session.renewal_at(datetime!(2026-12-16 00:00 UTC)), None);
    }

    #[test]
    fn persistent_session_renews_once_less_than_half_remains() {
        let session = session_from(START, SessionTerm::Persistent);

        assert_eq!(
            session.renewal_at(datetime!(2026-12-16 00:00:01 UTC)),
            Some(datetime!(2027-01-15 00:00:01 UTC))
        );
    }

    #[test]
    fn transient_session_renews_for_twelve_hours_after_the_half() {
        let session = session_from(START, SessionTerm::Transient);

        assert_eq!(session.renewal_at(datetime!(2026-12-01 06:00 UTC)), None);
        assert_eq!(
            session.renewal_at(datetime!(2026-12-01 06:00:01 UTC)),
            Some(datetime!(2026-12-01 18:00:01 UTC))
        );
    }
}
