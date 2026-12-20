use std::fs;

use super::*;
use crate::mcp::test_support::TempFolder;

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().expect("a parent")).expect("folder");
    fs::write(path, text).expect("written");
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).expect("readable")
}

/// Uma base antiga com banco, `-wal`, um objeto importado e um `mcp.stop`.
fn old_data() -> TempFolder {
    let old = TempFolder::new();
    let folder = old.path().join("daidalos");
    write(&folder.join("library.db"), "banco");
    write(&folder.join("library.db-wal"), "wal");
    write(&folder.join("objects").join("a.png"), "objeto");
    write(&folder.join("mcp.stop"), "stop");
    old
}

#[test]
fn the_old_library_and_its_files_move_to_the_new_folder() {
    let (old, new) = (old_data(), TempFolder::new());
    assert!(migrate_data_folder(old.path(), new.path()).expect("copied"));
    let folder = new.path().join(".daidalos");
    assert_eq!(read(&folder.join("library.db")), "banco");
    assert_eq!(read(&folder.join("library.db-wal")), "wal");
    assert_eq!(read(&folder.join("objects").join("a.png")), "objeto");
    assert!(!folder.join("mcp.stop").exists());
    assert_eq!(
        read(&old.path().join("daidalos").join("library.db")),
        "banco"
    );
}

#[test]
fn a_library_already_in_the_new_folder_is_never_overwritten() {
    let (old, new) = (old_data(), TempFolder::new());
    write(&library_path(new.path()), "mapas novos");
    assert!(!migrate_data_folder(old.path(), new.path()).expect("nothing to do"));
    assert_eq!(read(&library_path(new.path())), "mapas novos");
}

// O instalador cria a pasta (para o `mcp.stop`) antes de o app abrir.
#[test]
fn a_new_folder_without_a_library_still_receives_the_old_one() {
    let (old, new) = (old_data(), TempFolder::new());
    write(
        &new.path().join(".daidalos").join("library.db-shm"),
        "sobra",
    );
    assert!(migrate_data_folder(old.path(), new.path()).expect("copied"));
    assert_eq!(read(&library_path(new.path())), "banco");
    assert!(!new.path().join(".daidalos").join("library.db-shm").exists());
}

#[test]
fn a_fresh_install_copies_nothing() {
    let (old, new) = (TempFolder::new(), TempFolder::new());
    assert!(!awaits_migration(old.path(), new.path()));
    assert!(!migrate_data_folder(old.path(), new.path()).expect("nothing to do"));
    assert!(!new.path().join(".daidalos").exists());
}

#[test]
fn a_copy_that_fails_leaves_no_library_so_it_runs_again() {
    let (old, new) = (old_data(), TempFolder::new());
    write(
        &new.path().join(".daidalos").join("objects"),
        "um arquivo no caminho",
    );
    let error = migrate_data_folder(old.path(), new.path()).expect_err("blocked");
    assert!(error.to_string().contains(".daidalos"), "{error}");
    assert!(awaits_migration(old.path(), new.path()));
}
