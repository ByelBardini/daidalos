//! A imagem do mestre pelo driver: o que o arquivo leva e o "Tentar de novo".

use daidalos_core::export::export_master_image;

use super::*;
use crate::editor::export_options::fixtures::add_notes;

/// Uma sala de 4 × 4 com uma nota na camada de Notas.
fn noted_room() -> MapDocument {
    let mut map = room("Cripta", 4.0);
    add_notes(&mut map, &["Armadilha"]);
    map
}

fn master_options() -> ExportOptions {
    let mut chosen = options();
    chosen.layers.push(LayerId::FIFTH);
    chosen
}

/// Os bytes da imagem do mestre direto do core.
fn expected_master(map: &MapDocument) -> Vec<u8> {
    let textures = InMemoryTextureStore::default();
    let assets = PackRenderAssets::load(map, &textures, &InMemoryObjectStore::default());
    let mut bytes = Vec::new();
    export_master_image(map, &master_options(), &assets, &mut Silent, &mut bytes).expect("exports");
    bytes
}

#[test]
fn without_the_notes_layer_the_file_is_the_players_one_byte_for_byte() {
    let (mut fixture, sink) = saving_to_memory(1);
    let map = noted_room();
    fixture.driver.start(&map, options(), "Cripta");
    fixture.finish_jobs();
    let written = sink.committed(Path::new(DESTINATION)).expect("written");
    assert_eq!(written, expected_image(&room("Cripta", 4.0)));
}

#[test]
fn with_the_notes_layer_the_file_is_the_master_one_and_retry_keeps_it() {
    let sink = Arc::new(InMemoryExportSink::failing_once(io::ErrorKind::StorageFull));
    let picked = vec![Some(PathBuf::from(DESTINATION))];
    let mut fixture = Fixture::new(picked, sink.clone());
    let map = noted_room();
    fixture
        .driver
        .start(&map, master_options(), "Cripta (mestre)");
    fixture.finish_jobs();
    assert_eq!(reason_of(&fixture.status()), Some(ExportFailure::DiskFull));
    fixture.driver.retry();
    fixture.finish_jobs();
    let written = sink.committed(Path::new(DESTINATION)).expect("written");
    assert_ne!(written, expected_image(&map));
    assert_eq!(written, expected_master(&map));
    assert_eq!(fixture.picker.asked()[0].0, "Cripta (mestre)");
}
