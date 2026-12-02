//! A hora atual como porta: o domínio e o serviço nunca leem o relógio do sistema.

use time::OffsetDateTime;

/// De onde vem "agora"; os testes usam um relógio fixo que avança à mão.
///
/// # Examples
///
/// ```
/// use daidalos_server::ports::Clock;
/// use time::OffsetDateTime;
///
/// struct Epoch;
/// impl Clock for Epoch {
///     fn now(&self) -> OffsetDateTime {
///         OffsetDateTime::UNIX_EPOCH
///     }
/// }
///
/// assert_eq!(Epoch.now().unix_timestamp(), 0);
/// ```
pub trait Clock: Send + Sync {
    /// O instante atual, em UTC.
    fn now(&self) -> OffsetDateTime;
}
