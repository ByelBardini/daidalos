//! O `.lkmap` pelo mesmo caminho da imagem.

use super::*;

const LKMAP: &str = "saida/Cripta.lkmap";

fn lkmap_fixture(sink: Arc<dyn ExportSink>) -> Fixture {
    Fixture::new(vec![Some(PathBuf::from(LKMAP))], sink)
}

fn written(disk: &InMemoryExportSink) -> serde_json::Value {
    let bytes = disk.committed(Path::new(LKMAP)).expect("the file is saved");
    serde_json::from_slice(&bytes).expect("the file is JSON")
}

#[test]
fn the_lorkarium_request_asks_for_a_lkmap_and_writes_it() {
    let disk = Arc::new(InMemoryExportSink::default());
    let mut fixture = lkmap_fixture(disk.clone());
    let map = room("Cripta", 4.0);
    fixture.driver.start_lorkarium(&map, options(), "Cripta");
    let asked = vec![("Cripta".to_owned(), SaveKind::Lorkarium)];
    assert_eq!(fixture.picker.asked(), asked);
    fixture.finish_jobs();
    assert!(matches!(fixture.status(), ExportStatus::Done { .. }));
    assert_eq!(written(&disk)["format"], "lorkarium-map");
    assert_eq!(fixture.memory.peek().format, FormatChoice::Lorkarium);
}

#[test]
fn a_cancelled_lkmap_leaves_no_file() {
    let disk = Arc::new(InMemoryExportSink::default());
    let mut fixture = lkmap_fixture(disk.clone());
    let map = room("Cripta", 4.0);
    fixture.driver.start_lorkarium(&map, options(), "Cripta");
    fixture.driver.cancel();
    fixture.finish_jobs();
    assert_eq!(fixture.status(), ExportStatus::Idle);
    assert!(disk.committed(Path::new(LKMAP)).is_none());
}

#[test]
fn a_full_disk_fails_the_lkmap_and_retry_writes_a_lkmap_again() {
    let disk = Arc::new(InMemoryExportSink::failing_once(io::ErrorKind::StorageFull));
    let mut fixture = lkmap_fixture(disk.clone());
    let map = room("Cripta", 4.0);
    fixture.driver.start_lorkarium(&map, options(), "Cripta");
    fixture.finish_jobs();
    assert_eq!(reason_of(&fixture.status()), Some(ExportFailure::DiskFull));
    fixture.driver.retry();
    fixture.finish_jobs();
    assert_eq!(written(&disk)["format"], "lorkarium-map");
    assert_eq!(fixture.picker.asked().len(), 1);
}
