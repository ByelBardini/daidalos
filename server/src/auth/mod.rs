//! Autenticação na borda: o extrator `AuthUser` (sessão pelo `Authorization:
//! Bearer`) e o limite de tentativas do login.

mod bearer;
mod extractor;
mod rate_limit;

pub use bearer::bearer_token;
pub use extractor::AuthUser;
pub use rate_limit::{LoginRateLimiter, RateLimited};
