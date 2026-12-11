//! A máquina da atualização, pura: o que cada resposta da porta e cada botão
//! fazem com o estado. Quem fala com a porta é o
//! [`UpdateDriver`](super::UpdateDriver).

use crate::services::{DownloadChunk, UpdateVersion};

/// Onde a atualização está. `Postponed` vale até fechar o app.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::UpdateVersion;
/// use daidalos_app::state::AppUpdate;
///
/// let update = AppUpdate::default().on_found(Some(UpdateVersion::new("0.2.0")));
/// assert_eq!(update, AppUpdate::Available(UpdateVersion::new("0.2.0")));
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum AppUpdate {
    /// Nada a avisar: sem versão nova, ou a checagem não respondeu.
    #[default]
    Idle,
    /// Há versão nova, esperando "Atualizar agora" ou "Depois".
    Available(UpdateVersion),
    /// O instalador está vindo.
    Downloading {
        /// A versão que vem.
        version: UpdateVersion,
        /// Bytes já recebidos.
        received: u64,
        /// O tamanho do instalador, se o servidor disse.
        total: Option<u64>,
    },
    /// Baixado e com a assinatura conferida; falta instalar.
    Downloaded(UpdateVersion),
    /// O instalador está sendo aberto; o app vai fechar.
    Installing(UpdateVersion),
    /// O download ou a instalação falhou.
    Failed(UpdateVersion),
    /// "Depois": o aviso não volta.
    Postponed(UpdateVersion),
}

impl AppUpdate {
    /// A resposta da checagem.
    ///
    /// # Examples
    ///
    /// Ver [`AppUpdate`].
    #[must_use]
    pub fn on_found(self, found: Option<UpdateVersion>) -> Self {
        match (self, found) {
            (Self::Idle, Some(version)) => Self::Available(version),
            (update, _) => update,
        }
    }

    /// Se "Atualizar agora" / "Tentar de novo" vale neste estado.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::state::AppUpdate;
    ///
    /// assert!(!AppUpdate::Idle.can_download());
    /// ```
    #[must_use]
    pub fn can_download(&self) -> bool {
        matches!(self, Self::Available(_) | Self::Failed(_))
    }

    /// "Atualizar agora" ou "Tentar de novo": o download começa do zero.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::state::AppUpdate;
    ///
    /// assert_eq!(AppUpdate::Idle.start_download(), AppUpdate::Idle);
    /// ```
    #[must_use]
    pub fn start_download(self) -> Self {
        match self {
            Self::Available(version) | Self::Failed(version) => Self::Downloading {
                version,
                received: 0,
                total: None,
            },
            update => update,
        }
    }

    /// Soma um pedaço recebido.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::services::DownloadChunk;
    /// use daidalos_app::state::AppUpdate;
    ///
    /// let chunk = DownloadChunk { bytes: 10, total: None };
    /// assert_eq!(AppUpdate::Idle.on_chunk(chunk), AppUpdate::Idle);
    /// ```
    #[must_use]
    pub fn on_chunk(self, chunk: DownloadChunk) -> Self {
        match self {
            Self::Downloading {
                version, received, ..
            } => Self::Downloading {
                version,
                received: received.saturating_add(chunk.bytes),
                total: chunk.total,
            },
            update => update,
        }
    }

    /// O download terminou: `true` quando o instalador veio e a assinatura
    /// confere.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::state::AppUpdate;
    ///
    /// assert_eq!(AppUpdate::Idle.on_download_end(true), AppUpdate::Idle);
    /// ```
    #[must_use]
    pub fn on_download_end(self, succeeded: bool) -> Self {
        match self {
            Self::Downloading { version, .. } if succeeded => Self::Downloaded(version),
            Self::Downloading { version, .. } => Self::Failed(version),
            update => update,
        }
    }

    /// A instalação foi pedida; só vale com o instalador baixado.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::state::AppUpdate;
    ///
    /// assert_eq!(AppUpdate::Idle.start_install(), AppUpdate::Idle);
    /// ```
    #[must_use]
    pub fn start_install(self) -> Self {
        match self {
            Self::Downloaded(version) => Self::Installing(version),
            update => update,
        }
    }

    /// O instalador não rodou.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::state::AppUpdate;
    ///
    /// assert_eq!(AppUpdate::Idle.on_install_failed(), AppUpdate::Idle);
    /// ```
    #[must_use]
    pub fn on_install_failed(self) -> Self {
        match self {
            Self::Installing(version) => Self::Failed(version),
            update => update,
        }
    }

    /// "Depois".
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::state::AppUpdate;
    ///
    /// assert_eq!(AppUpdate::Idle.postpone(), AppUpdate::Idle);
    /// ```
    #[must_use]
    pub fn postpone(self) -> Self {
        match self {
            Self::Available(version) | Self::Failed(version) => Self::Postponed(version),
            update => update,
        }
    }

    /// A porcentagem baixada, até 100; `None` fora do download ou sem o
    /// tamanho total.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::state::AppUpdate;
    ///
    /// assert_eq!(AppUpdate::Idle.percent(), None);
    /// ```
    #[must_use]
    pub fn percent(&self) -> Option<u8> {
        let Self::Downloading {
            received,
            total: Some(total),
            ..
        } = self
        else {
            return None;
        };
        let percent = (u128::from(*received) * 100).checked_div(u128::from(*total))?;
        u8::try_from(percent.min(100)).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version() -> UpdateVersion {
        UpdateVersion::new("0.2.0")
    }

    fn available() -> AppUpdate {
        AppUpdate::Available(version())
    }

    fn downloading(received: u64, total: Option<u64>) -> AppUpdate {
        AppUpdate::Downloading {
            version: version(),
            received,
            total,
        }
    }

    fn chunk(bytes: u64, total: Option<u64>) -> DownloadChunk {
        DownloadChunk { bytes, total }
    }

    #[test]
    fn check_without_a_newer_version_stays_idle() {
        assert_eq!(AppUpdate::Idle.on_found(None), AppUpdate::Idle);
    }

    #[test]
    fn newer_version_becomes_available_with_its_number() {
        let update = AppUpdate::Idle.on_found(Some(version()));
        assert_eq!(update, available());
    }

    #[test]
    fn update_now_starts_downloading_from_zero() {
        assert_eq!(available().start_download(), downloading(0, None));
    }

    #[test]
    fn chunks_add_up_to_the_percentage() {
        let update = downloading(0, None)
            .on_chunk(chunk(50, Some(200)))
            .on_chunk(chunk(34, Some(200)));
        assert_eq!(update, downloading(84, Some(200)));
        assert_eq!(update.percent(), Some(42));
    }

    #[test]
    fn percentage_never_passes_one_hundred() {
        let update = downloading(0, None).on_chunk(chunk(300, Some(200)));
        assert_eq!(update.percent(), Some(100));
    }

    #[test]
    fn download_without_content_length_has_no_percentage() {
        let update = downloading(0, None).on_chunk(chunk(50, None));
        assert_eq!(update, downloading(50, None));
        assert_eq!(update.percent(), None);
    }

    #[test]
    fn zero_content_length_has_no_percentage() {
        assert_eq!(downloading(0, Some(0)).percent(), None);
    }

    #[test]
    fn huge_totals_do_not_overflow_the_percentage() {
        let update = downloading(u64::MAX / 2, Some(u64::MAX));
        assert_eq!(update.percent(), Some(49));
    }

    #[test]
    fn finished_download_waits_to_be_installed() {
        let update = downloading(200, Some(200)).on_download_end(true);
        assert_eq!(update, AppUpdate::Downloaded(version()));
    }

    #[test]
    fn failed_download_can_be_tried_again_from_zero() {
        let failed = downloading(80, Some(200)).on_download_end(false);
        assert_eq!(failed, AppUpdate::Failed(version()));
        assert!(failed.can_download());
        assert_eq!(failed.start_download(), downloading(0, None));
    }

    #[test]
    fn only_available_and_failed_accept_a_download() {
        let refused = [
            AppUpdate::Idle,
            downloading(1, None),
            AppUpdate::Downloaded(version()),
            AppUpdate::Installing(version()),
            AppUpdate::Postponed(version()),
        ];
        for update in refused {
            assert!(!update.can_download(), "{update:?}");
            assert_eq!(update.clone().start_download(), update);
        }
    }

    #[test]
    fn postponed_update_does_not_come_back() {
        let postponed = available().postpone();
        assert_eq!(postponed, AppUpdate::Postponed(version()));
        let checked_again = postponed.clone().on_found(Some(version()));
        assert_eq!(checked_again, postponed);
    }

    #[test]
    fn failed_download_can_be_postponed() {
        let update = AppUpdate::Failed(version()).postpone();
        assert_eq!(update, AppUpdate::Postponed(version()));
    }

    #[test]
    fn running_download_cannot_be_postponed() {
        assert_eq!(downloading(1, None).postpone(), downloading(1, None));
    }

    #[test]
    fn install_starts_only_after_the_download() {
        let update = AppUpdate::Downloaded(version()).start_install();
        assert_eq!(update, AppUpdate::Installing(version()));
        assert_eq!(available().start_install(), available());
    }

    #[test]
    fn installer_that_does_not_run_fails_the_update() {
        let update = AppUpdate::Installing(version()).on_install_failed();
        assert_eq!(update, AppUpdate::Failed(version()));
    }
}
