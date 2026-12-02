//! A máquina da sessão do app, sem UI nem I/O: decide o que mostrar na
//! abertura, depois do login, do logout e de um 401. Os efeitos no cofre saem
//! como [`SessionEffect`] para o `SessionDriver` aplicar.

use std::time::Duration;

use daidalos_api::auth::{LoginResponse, SessionUser};

use crate::services::{AuthFailure, SessionToken};

const MAX_RETRY_DELAY_SECS: u64 = 10;

/// Por que o login aparece com um aviso.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignedOutNotice {
    /// O server recusou o token: "Sua sessão terminou".
    SessionEnded,
}

/// Em que ponto a sessão do app está.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionPhase {
    /// Há token guardado e o `GET /me` ainda não respondeu.
    Checking,
    /// O server não respondeu; o token guardado continua valendo.
    Reconnecting {
        /// Quantas conferências seguidas ficaram sem resposta (1 na primeira).
        attempt: u32,
    },
    /// Sem sessão: a tela de login.
    SignedOut {
        /// O aviso mostrado acima do formulário.
        notice: Option<SignedOutNotice>,
    },
    /// Sessão conferida.
    SignedIn {
        /// A conta da sessão.
        user: SessionUser,
        /// O token para o `Authorization: Bearer`.
        token: SessionToken,
        /// Se o token está no cofre ("Manter conectado").
        remember: bool,
    },
}

/// O que o driver faz no cofre depois de uma transição.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionEffect {
    /// Grava o token ("Manter conectado" marcado).
    StoreToken(SessionToken),
    /// Apaga o token guardado.
    ClearStoredToken,
}

/// A fase seguinte e os efeitos a aplicar, nessa ordem.
pub type SessionTransition = (SessionPhase, Vec<SessionEffect>);

impl SessionPhase {
    /// A fase da abertura: com token guardado, confere; sem, vai ao login.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::services::SessionToken;
    /// use daidalos_app::state::SessionPhase;
    ///
    /// assert_eq!(SessionPhase::at_launch(Some(SessionToken::new("t"))), SessionPhase::Checking);
    /// assert_eq!(SessionPhase::at_launch(None), SessionPhase::SignedOut { notice: None });
    /// ```
    #[must_use]
    pub fn at_launch(stored: Option<SessionToken>) -> Self {
        stored.map_or(Self::SignedOut { notice: None }, |_| Self::Checking)
    }

    /// A resposta do `GET /me` com o token guardado. Só o 401 apaga o token;
    /// sem resposta, conta mais uma tentativa e mantém o token.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::services::{AuthFailure, SessionToken};
    /// use daidalos_app::state::SessionPhase;
    ///
    /// let token = SessionToken::new("t");
    /// let (phase, effects) = SessionPhase::Checking.on_me_result(token, Err(AuthFailure::Offline));
    /// assert_eq!(phase, SessionPhase::Reconnecting { attempt: 1 });
    /// assert_eq!(effects, Vec::new());
    /// ```
    #[must_use]
    pub fn on_me_result(
        self,
        token: SessionToken,
        result: Result<SessionUser, AuthFailure>,
    ) -> SessionTransition {
        match result {
            Ok(user) => (Self::signed_in(user, token, true), Vec::new()),
            Err(AuthFailure::Unauthenticated) => Self::on_unauthorized(),
            Err(_) => (self.next_reconnect(), Vec::new()),
        }
    }

    /// O login deu certo; o token vai ao cofre só com "Manter conectado".
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_api::auth::{LoginResponse, SessionUser, UserRole};
    /// use daidalos_app::state::SessionPhase;
    ///
    /// let user = SessionUser { id: "1".into(), username: "mestre".into(), role: UserRole::Admin };
    /// let response = LoginResponse { token: "t".into(), user };
    /// let (_, effects) = SessionPhase::on_signed_in(response, false);
    /// assert_eq!(effects, Vec::new());
    /// ```
    #[must_use]
    pub fn on_signed_in(response: LoginResponse, remember: bool) -> SessionTransition {
        let token = SessionToken::new(response.token);
        let effects = if remember {
            vec![SessionEffect::StoreToken(token.clone())]
        } else {
            Vec::new()
        };
        (Self::signed_in(response.user, token, remember), effects)
    }

    /// O mestre saiu: login sem aviso e o cofre limpo, sempre.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::state::{SessionEffect, SessionPhase};
    ///
    /// let (phase, effects) = SessionPhase::on_signed_out();
    /// assert_eq!(phase, SessionPhase::SignedOut { notice: None });
    /// assert_eq!(effects, vec![SessionEffect::ClearStoredToken]);
    /// ```
    #[must_use]
    pub fn on_signed_out() -> SessionTransition {
        let phase = Self::SignedOut { notice: None };
        (phase, vec![SessionEffect::ClearStoredToken])
    }

    /// O server recusou o token (401): login com "Sua sessão terminou" e o
    /// cofre limpo.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::state::{SessionPhase, SignedOutNotice};
    ///
    /// let (phase, _) = SessionPhase::on_unauthorized();
    /// let notice = Some(SignedOutNotice::SessionEnded);
    /// assert_eq!(phase, SessionPhase::SignedOut { notice });
    /// ```
    #[must_use]
    pub fn on_unauthorized() -> SessionTransition {
        let phase = Self::SignedOut {
            notice: Some(SignedOutNotice::SessionEnded),
        };
        (phase, vec![SessionEffect::ClearStoredToken])
    }

    fn signed_in(user: SessionUser, token: SessionToken, remember: bool) -> Self {
        Self::SignedIn {
            user,
            token,
            remember,
        }
    }

    fn next_reconnect(self) -> Self {
        let previous = match self {
            Self::Reconnecting { attempt } => attempt,
            _ => 0,
        };
        Self::Reconnecting {
            attempt: previous.saturating_add(1),
        }
    }
}

/// A espera antes de conferir de novo depois da tentativa `attempt` sem
/// resposta: 1, 2, 4, 8 e depois 10 s para sempre.
///
/// # Examples
///
/// ```
/// use std::time::Duration;
/// use daidalos_app::state::retry_delay;
///
/// assert_eq!(retry_delay(3), Duration::from_secs(4));
/// assert_eq!(retry_delay(40), Duration::from_secs(10));
/// ```
#[must_use]
pub fn retry_delay(attempt: u32) -> Duration {
    let doublings = attempt.saturating_sub(1);
    let secs = 2_u64
        .checked_pow(doublings)
        .map_or(MAX_RETRY_DELAY_SECS, |secs| secs.min(MAX_RETRY_DELAY_SECS));
    Duration::from_secs(secs)
}

#[cfg(test)]
mod tests {
    use daidalos_api::auth::UserRole;

    use super::*;

    fn master() -> SessionUser {
        SessionUser {
            id: String::from("1"),
            username: String::from("mestre"),
            role: UserRole::Admin,
        }
    }

    fn token() -> SessionToken {
        SessionToken::new("guardado")
    }

    fn login_response() -> LoginResponse {
        LoginResponse {
            token: String::from("novo"),
            user: master(),
        }
    }

    #[test]
    fn launch_without_stored_token_goes_to_login_without_notice() {
        assert_eq!(
            SessionPhase::at_launch(None),
            SessionPhase::SignedOut { notice: None }
        );
    }

    #[test]
    fn launch_with_stored_token_waits_for_the_check() {
        assert_eq!(
            SessionPhase::at_launch(Some(token())),
            SessionPhase::Checking
        );
    }

    #[test]
    fn me_ok_signs_in_remembered_without_effects() {
        let (phase, effects) = SessionPhase::Checking.on_me_result(token(), Ok(master()));
        let expected = SessionPhase::SignedIn {
            user: master(),
            token: token(),
            remember: true,
        };
        assert_eq!(phase, expected);
        assert_eq!(effects, Vec::new());
    }

    #[test]
    fn me_unauthenticated_ends_session_and_clears_vault() {
        let result = Err(AuthFailure::Unauthenticated);
        let (phase, effects) = SessionPhase::Checking.on_me_result(token(), result);
        let notice = Some(SignedOutNotice::SessionEnded);
        assert_eq!(phase, SessionPhase::SignedOut { notice });
        assert_eq!(effects, vec![SessionEffect::ClearStoredToken]);
    }

    #[test]
    fn me_offline_counts_attempts_and_keeps_vault() {
        let offline = Err(AuthFailure::Offline);
        let (first, first_effects) = SessionPhase::Checking.on_me_result(token(), offline.clone());
        let (second, second_effects) = first.clone().on_me_result(token(), offline);
        assert_eq!(first, SessionPhase::Reconnecting { attempt: 1 });
        assert_eq!(second, SessionPhase::Reconnecting { attempt: 2 });
        assert_eq!((first_effects, second_effects), (Vec::new(), Vec::new()));
    }

    #[test]
    fn me_unexpected_reconnects_like_offline() {
        let result = Err(AuthFailure::Unexpected);
        let (phase, effects) = SessionPhase::Checking.on_me_result(token(), result);
        assert_eq!(phase, SessionPhase::Reconnecting { attempt: 1 });
        assert_eq!(effects, Vec::new());
    }

    #[test]
    fn retry_delay_doubles_until_ten_seconds() {
        let delays: Vec<u64> = (1..=7).map(|n| retry_delay(n).as_secs()).collect();
        assert_eq!(delays, vec![1, 2, 4, 8, 10, 10, 10]);
        assert_eq!(retry_delay(u32::MAX), Duration::from_secs(10));
    }

    #[test]
    fn sign_in_with_remember_stores_token() {
        let (phase, effects) = SessionPhase::on_signed_in(login_response(), true);
        let stored = SessionToken::new("novo");
        assert_eq!(effects, vec![SessionEffect::StoreToken(stored.clone())]);
        let expected = SessionPhase::SignedIn {
            user: master(),
            token: stored,
            remember: true,
        };
        assert_eq!(phase, expected);
    }

    #[test]
    fn sign_in_without_remember_keeps_token_in_memory_only() {
        let (phase, effects) = SessionPhase::on_signed_in(login_response(), false);
        assert_eq!(effects, Vec::new());
        assert!(matches!(
            phase,
            SessionPhase::SignedIn {
                remember: false,
                ..
            }
        ));
    }

    #[test]
    fn sign_out_clears_vault_without_notice() {
        let (phase, effects) = SessionPhase::on_signed_out();
        assert_eq!(phase, SessionPhase::SignedOut { notice: None });
        assert_eq!(effects, vec![SessionEffect::ClearStoredToken]);
    }

    #[test]
    fn unauthorized_ends_session_and_clears_vault() {
        let (phase, effects) = SessionPhase::on_unauthorized();
        let notice = Some(SignedOutNotice::SessionEnded);
        assert_eq!(phase, SessionPhase::SignedOut { notice });
        assert_eq!(effects, vec![SessionEffect::ClearStoredToken]);
    }
}
