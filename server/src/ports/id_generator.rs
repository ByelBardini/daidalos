//! Ids novos como porta: o serviço nunca sorteia um `Uuid` sozinho.

use uuid::Uuid;

/// Fonte dos ids das linhas novas; os testes usam uma sequência previsível.
///
/// # Examples
///
/// ```
/// use daidalos_server::ports::IdGenerator;
/// use uuid::Uuid;
///
/// struct AlwaysMax;
/// impl IdGenerator for AlwaysMax {
///     fn new_id(&self) -> Uuid {
///         Uuid::max()
///     }
/// }
///
/// assert_eq!(AlwaysMax.new_id(), Uuid::max());
/// ```
pub trait IdGenerator: Send + Sync {
    /// Um id que ainda não foi usado.
    fn new_id(&self) -> Uuid;
}
