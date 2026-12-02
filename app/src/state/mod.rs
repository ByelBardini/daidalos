//! Estado da aplicação fora dos componentes: a sessão (máquina pura e o
//! driver que a executa contra os `services`).

mod session;
mod session_driver;

pub use session::{SessionEffect, SessionPhase, SessionTransition, SignedOutNotice, retry_delay};
pub use session_driver::SessionDriver;
