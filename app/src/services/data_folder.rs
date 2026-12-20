//! Onde os dados moram: `<perfil>/.daidalos`. Fora do `AppData` de propósito: o
//! Windows dá aos programas abertos por um app da loja (o Claude desktop, e com
//! ele o `--mcp`) uma cópia privada do `AppData`, e os mapas criados ali não
//! apareciam no Daidalos.

use std::io;
use std::path::{Path, PathBuf};

use super::library_path;

/// O nome da pasta de dados dentro da base.
pub const APP_FOLDER: &str = ".daidalos";

/// A pasta de dados das versões antigas, dentro do `AppData`.
const OLD_APP_FOLDER: &str = "daidalos";

const DATABASE: &str = "library.db";
const DATABASE_SIDE_FILES: [&str; 2] = ["library.db-wal", "library.db-shm"];

/// A base da pasta de dados (o perfil do usuário); `None` quando o sistema não
/// informa.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::{APP_FOLDER, data_base};
///
/// let folder = data_base().map(|base| base.join(APP_FOLDER));
/// assert!(folder.is_none_or(|folder| folder.ends_with(".daidalos")));
/// ```
#[must_use]
pub fn data_base() -> Option<PathBuf> {
    dirs::home_dir()
}

/// Os dados antigos não puderam ser copiados.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::MigrationError;
///
/// let error = MigrationError {
///     from: "velha".into(),
///     to: "nova".into(),
///     source: std::io::ErrorKind::PermissionDenied.into(),
/// };
/// assert!(error.to_string().contains("velha"));
/// ```
#[derive(Debug, thiserror::Error)]
#[error("cannot copy the data from {from} to {to}: {source}")]
pub struct MigrationError {
    /// A pasta antiga.
    pub from: PathBuf,
    /// A pasta nova.
    pub to: PathBuf,
    /// A falha do sistema de arquivos.
    pub source: io::Error,
}

/// Se há uma biblioteca na pasta antiga e nenhuma na nova.
///
/// # Examples
///
/// ```
/// use std::path::Path;
/// use daidalos_app::services::awaits_migration;
///
/// assert!(!awaits_migration(Path::new("sem-nada"), Path::new("sem-nada")));
/// ```
#[must_use]
pub fn awaits_migration(old_base: &Path, base: &Path) -> bool {
    !library_path(base).exists() && old_base.join(OLD_APP_FOLDER).join(DATABASE).exists()
}

/// Copia `<old_base>/daidalos` para `<base>/.daidalos` quando
/// [`awaits_migration`]; a pasta antiga fica como reserva. O `library.db` é o
/// último a chegar, então uma cópia interrompida recomeça na próxima abertura.
/// Devolve se copiou.
///
/// # Errors
///
/// [`MigrationError`] se um arquivo não puder ser lido ou gravado.
///
/// # Examples
///
/// ```
/// use std::path::Path;
/// use daidalos_app::services::migrate_data_folder;
///
/// let copied = migrate_data_folder(Path::new("sem-nada"), Path::new("sem-nada"));
/// assert!(!copied.expect("nothing to copy"));
/// ```
pub fn migrate_data_folder(old_base: &Path, base: &Path) -> Result<bool, MigrationError> {
    if !awaits_migration(old_base, base) {
        return Ok(false);
    }
    let from = old_base.join(OLD_APP_FOLDER);
    let to = base.join(APP_FOLDER);
    match copy_data(&from, &to) {
        Ok(()) => Ok(true),
        Err(source) => Err(MigrationError { from, to, source }),
    }
}

fn copy_data(from: &Path, to: &Path) -> io::Result<()> {
    copy_tree(from, to)?;
    for name in DATABASE_SIDE_FILES {
        copy_side_file(&from.join(name), &to.join(name))?;
    }
    let partial = to.join("library.db.part");
    std::fs::copy(from.join(DATABASE), &partial)?;
    std::fs::rename(partial, to.join(DATABASE))
}

/// Um `-wal` que sobrou na pasta nova sem o banco dele corromperia a cópia.
fn copy_side_file(from: &Path, to: &Path) -> io::Result<()> {
    if from.exists() {
        return std::fs::copy(from, to).map(drop);
    }
    match std::fs::remove_file(to) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Copia tudo menos os arquivos do banco (vão depois, na ordem certa) e o
/// pedido de saída do instalador.
fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        let target = to.join(&name);
        if entry.file_type()?.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else if !is_left_behind(&name.to_string_lossy()) {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

fn is_left_behind(name: &str) -> bool {
    name == DATABASE || DATABASE_SIDE_FILES.contains(&name) || name == "mcp.stop"
}

#[cfg(test)]
mod tests;
