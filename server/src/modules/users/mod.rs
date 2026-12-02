//! Contas: o nome e a senha válidos, o repositório e a criação (pela CLI).
//! Sem rota HTTP: o login mora no módulo de sessões.

mod domain;
mod error;
mod repository;
mod service;

pub use domain::{NewPassword, User, Username, parse_role, role_label};
pub use error::UsersError;
pub(crate) use repository::UserRow;
pub use repository::{PgUserRepository, UserRepository, UserRepositoryError, UserRepositoryFuture};
pub use service::{InitialAdminOutcome, UsersService};
