//! O aviso de andamento da exportação, que também é por onde se pede para parar.

/// A resposta a cada aviso de andamento.
///
/// # Examples
///
/// ```
/// use daidalos_core::export::Flow;
///
/// assert_ne!(Flow::Continue, Flow::Cancel);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    /// Segue gerando.
    Continue,
    /// Para: nada é escrito no destino.
    Cancel,
}

/// Quem acompanha a exportação.
///
/// # Examples
///
/// ```
/// use daidalos_core::export::{ExportProgress, Flow};
///
/// struct LastSeen(u8);
///
/// impl ExportProgress for LastSeen {
///     fn report(&mut self, percent: u8) -> Flow {
///         self.0 = percent;
///         Flow::Continue
///     }
/// }
///
/// let mut seen = LastSeen(0);
/// assert_eq!(seen.report(45), Flow::Continue);
/// assert_eq!(seen.0, 45);
/// ```
pub trait ExportProgress {
    /// Recebe o quanto já foi feito, de 0 a 100, sem nunca voltar. O desenho
    /// vai até 90 e a codificação fecha em 100; depois que o desenho acaba a
    /// resposta já não é ouvida.
    fn report(&mut self, percent: u8) -> Flow;
}
