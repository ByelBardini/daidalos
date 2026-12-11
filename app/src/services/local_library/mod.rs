//! A biblioteca no banco SQLite do computador (o único lugar do app que usa
//! `sqlx`): mapas, pastas, tags e lixeira, sem dono e sem server.

mod database;
mod folders;
mod listing;
mod map_row;
mod maps;
mod opener;
mod repository;
mod tags;
mod trash;

#[cfg(test)]
mod fixtures;

use std::fmt::Display;

use sqlx::{Sqlite, Transaction};

pub use database::{LocalDatabase, LocalDatabaseError, library_path};
pub use folders::LocalFolders;
pub use maps::LocalMaps;
pub use opener::LocalLibraryOpener;
pub use repository::LocalLibraryRepository;
pub use tags::LocalTags;
pub use trash::{LocalTrash, PurgeReport};

use super::LibraryFailure;

async fn begin(database: &LocalDatabase) -> Result<Transaction<'static, Sqlite>, LibraryFailure> {
    database.write().await.map_err(query_failed)
}

async fn commit(transaction: Transaction<'static, Sqlite>) -> Result<(), LibraryFailure> {
    transaction.commit().await.map_err(query_failed)
}

/// Falha de consulta: o detalhe fica no log, a tela recebe o genérico.
#[expect(
    clippy::needless_pass_by_value,
    reason = "usada direto em `map_err`, que entrega o erro por valor"
)]
fn query_failed(error: sqlx::Error) -> LibraryFailure {
    tracing::error!(%error, "local library query failed");
    LibraryFailure::Storage
}

/// Linha fora da regra (documento ilegível, nome ou contagem impossíveis).
fn corrupt_row(id: &str, reason: impl Display) -> LibraryFailure {
    tracing::error!(%id, %reason, "local library row is corrupt");
    LibraryFailure::Storage
}
