//! A linha de comando do binário: sem argumentos sobe a API; `user create`
//! cria uma conta (a única forma de criar contas, spec §8).

mod command;
mod create_user;
mod password_prompt;

pub use command::{CliCommand, CliUsageError};
pub use create_user::{CreateUserError, NewAccount, create_user_with, run_create_user};
pub use password_prompt::{PasswordPrompt, TerminalPasswordPrompt};
