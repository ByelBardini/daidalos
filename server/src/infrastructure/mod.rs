//! Um adaptador real por porta de `crate::ports`; só aqui moram as libs de
//! terceiros que eles embrulham (`argon2`, `sha2`, `rand`).

pub mod clock;
pub mod id;
pub mod password;
pub mod session_tokens;

pub use clock::SystemClock;
pub use id::UuidV7Generator;
pub use password::Argon2PasswordHasher;
pub use session_tokens::RandomSessionTokens;
