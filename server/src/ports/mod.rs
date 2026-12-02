//! Portas de I/O que não são banco: relógio, hash de senha, token de sessão e
//! gerador de id. Cada trait tem um adaptador real em `crate::infrastructure` e
//! os testes trocam por fakes nomeados.

pub mod clock;
pub mod id_generator;
pub mod password_hasher;
pub mod session_tokens;

pub use clock::Clock;
pub use id_generator::IdGenerator;
pub use password_hasher::{PasswordHash, PasswordHashError, PasswordHasher};
pub use session_tokens::{SessionToken, SessionTokenError, SessionTokens, TokenDigest};
