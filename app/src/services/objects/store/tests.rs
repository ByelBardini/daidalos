use std::path::{Path, PathBuf};

use super::*;

/// PNG cinza de `width` × `height`, sem compressão (o app não codifica imagem).
fn png(width: u32, height: u32) -> Vec<u8> {
    let mut header = [width.to_be_bytes(), height.to_be_bytes()].concat();
    header.extend([8, 0, 0, 0, 0]);
    let row = usize::try_from(width).expect("small") + 1;
    let raw = vec![0_u8; row * usize::try_from(height).expect("small")];
    let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    push_chunk(&mut bytes, *b"IHDR", &header);
    push_chunk(&mut bytes, *b"IDAT", &zlib_stored(&raw));
    push_chunk(&mut bytes, *b"IEND", &[]);
    bytes
}

fn push_chunk(out: &mut Vec<u8>, kind: [u8; 4], body: &[u8]) {
    out.extend(u32::try_from(body.len()).expect("small").to_be_bytes());
    let tagged = [&kind[..], body].concat();
    let crc = tagged.iter().fold(u32::MAX, |crc, byte| {
        (0..8).fold(crc ^ u32::from(*byte), |bits, _| {
            (bits >> 1) ^ (0xEDB8_8320 * (bits & 1))
        })
    });
    out.extend(tagged);
    out.extend((!crc).to_be_bytes());
}

fn zlib_stored(raw: &[u8]) -> Vec<u8> {
    let mut out = vec![0x78, 0x01];
    let mut blocks = raw.chunks(0xFFFF).peekable();
    while let Some(block) = blocks.next() {
        let len = u16::try_from(block.len()).expect("chunked");
        out.push(u8::from(blocks.peek().is_none()));
        out.extend(len.to_le_bytes());
        out.extend((!len).to_le_bytes());
        out.extend(block);
    }
    let (low, high) = raw.iter().fold((1_u32, 0_u32), |(low, high), byte| {
        let low = (low + u32::from(*byte)) % 65521;
        (low, (high + low) % 65521)
    });
    out.extend(((high << 16) | low).to_be_bytes());
    out
}

/// Pasta própria de cada teste, apagada no fim.
struct TempFolder(PathBuf);

impl TempFolder {
    fn new(test: &str) -> Self {
        let name = format!("daidalos-objects-{}-{test}", std::process::id());
        let path = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&path);
        Self(path)
    }

    fn store(&self) -> LocalObjectStore {
        LocalObjectStore::at(self.0.clone())
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn size(object: &UploadedObject) -> (f32, f32) {
    (object.size.width(), object.size.height())
}

#[test]
fn import_sizes_the_height_by_the_image_proportion() {
    let folder = TempFolder::new("proportion");
    let object = folder
        .store()
        .import(&png(420, 280), "Mesa", 3.0)
        .expect("valid");
    assert_eq!(size(&object), (3.0, 2.0));
    assert_eq!(object.name, "Mesa");
}

#[test]
fn reimporting_the_same_content_updates_instead_of_duplicating() {
    let folder = TempFolder::new("reimport");
    let store = folder.store();
    let bytes = png(420, 280);
    let first = store.import(&bytes, "Mesa", 3.0).expect("valid");
    store.import(&png(10, 10), "Outro", 1.0).expect("valid");
    let second = store.import(&bytes, "  Mesa grande ", 6.0).expect("valid");
    let listed = store.list().expect("readable");
    assert_eq!(first.hash, second.hash);
    assert_eq!(listed.len(), 2);
    assert_eq!(listed[0], second);
    assert_eq!(
        (second.name.as_str(), size(&second)),
        ("Mesa grande", (6.0, 4.0))
    );
}

#[test]
fn list_and_load_survive_reopening_the_folder() {
    let folder = TempFolder::new("reopen");
    let bytes = png(4, 4);
    let object = folder.store().import(&bytes, "Pedra", 1.0).expect("valid");
    let reopened = folder.store();
    assert_eq!(reopened.list().expect("readable"), vec![object.clone()]);
    assert_eq!(reopened.load(&object.hash).expect("readable"), Some(bytes));
}

#[test]
fn empty_folder_lists_nothing_and_unknown_hash_is_none() {
    let folder = TempFolder::new("empty");
    let hash = ContentHash::from_hex(&"ab".repeat(32)).expect("hex");
    assert_eq!(folder.store().list(), Ok(vec![]));
    assert_eq!(folder.store().load(&hash), Ok(None));
}

#[test]
fn image_over_the_core_limit_is_refused_and_nothing_is_written() {
    let folder = TempFolder::new("too-large");
    let error = folder
        .store()
        .import(&png(4096, 1), "Enorme", 1.0)
        .expect_err("over 2048");
    assert!(matches!(error, ObjectStoreError::Image(_)), "{error}");
    assert!(error.to_string().contains("4096 x 1"), "{error}");
    assert!(!folder.path().exists());
}

#[test]
fn width_outside_the_range_cites_the_value() {
    let store = InMemoryObjectStore::default();
    for (width, shown) in [(0.0, "got 0"), (21.0, "got 21"), (f32::NAN, "got NaN")] {
        let error = store.import(&png(4, 4), "Pedra", width).expect_err(shown);
        assert!(error.to_string().ends_with(shown), "{error}");
    }
    assert!(store.import(&png(4, 4), "Pedra", MIN_UPLOAD_WIDTH).is_ok());
    assert!(store.import(&png(4, 4), "Pedra", MAX_UPLOAD_WIDTH).is_ok());
}

#[test]
fn blank_name_cites_the_value() {
    let store = InMemoryObjectStore::default();
    let error = store.import(&png(4, 4), "   ", 1.0).expect_err("blank");
    assert_eq!(
        error.to_string(),
        r#"object name must have at least one visible character, got "   ""#
    );
}

#[test]
fn height_outside_the_document_range_is_refused() {
    let store = InMemoryObjectStore::default();
    let error = store
        .import(&png(1, 4), "Poste", 20.0)
        .expect_err("80 cells");
    assert!(error.to_string().ends_with("got 80"), "{error}");
}

#[test]
fn corrupted_index_cites_the_path_and_keeps_every_file() {
    let folder = TempFolder::new("corrupted");
    let store = folder.store();
    let object = store.import(&png(4, 4), "Pedra", 1.0).expect("valid");
    let index = folder.path().join("index.json");
    std::fs::write(&index, "{not json").expect("writable");
    for error in [
        store.list().expect_err("corrupted"),
        store
            .import(&png(8, 8), "Nova", 1.0)
            .expect_err("corrupted"),
    ] {
        assert!(error.to_string().contains("index.json"), "{error}");
    }
    assert_eq!(std::fs::read_to_string(&index).expect("kept"), "{not json");
    assert!(store.load(&object.hash).expect("readable").is_some());
    let files = std::fs::read_dir(folder.path()).expect("readable").count();
    assert_eq!(files, 3, "index, its lock and the first image only");
}

#[test]
fn unusable_folder_cites_the_path() {
    let folder = TempFolder::new("blocked");
    std::fs::write(folder.path(), b"file").expect("writable");
    let error = folder
        .store()
        .import(&png(4, 4), "Pedra", 1.0)
        .expect_err("root is a file");
    std::fs::remove_file(folder.path()).expect("cleanup");
    assert!(error.to_string().contains("daidalos-objects-"), "{error}");
}

#[test]
fn memory_store_matches_the_file_store() {
    let store = InMemoryObjectStore::default();
    let bytes = png(420, 280);
    store.import(&bytes, "Mesa", 3.0).expect("valid");
    let object = store.import(&bytes, "Mesa 2", 3.0).expect("valid");
    assert_eq!(store.list(), Ok(vec![object.clone()]));
    assert_eq!(store.load(&object.hash), Ok(Some(bytes)));
}

#[test]
fn keep_stores_the_image_without_listing_it() {
    let folder = TempFolder::new("keep");
    let bytes = png(420, 280);
    let stores: [Box<dyn ObjectStore>; 2] = [
        Box::new(folder.store()),
        Box::new(InMemoryObjectStore::default()),
    ];
    for store in stores {
        let image = store.keep(&bytes).expect("valid");
        assert_eq!(Ok(&image), check_texture_image(&bytes).as_ref());
        assert_eq!(store.load(&image.hash), Ok(Some(bytes.clone())));
        assert_eq!(store.list(), Ok(vec![]));
    }
}

#[test]
fn keep_refuses_bytes_that_are_not_an_image() {
    let folder = TempFolder::new("keep-refused");
    let stores: [Box<dyn ObjectStore>; 2] = [
        Box::new(folder.store()),
        Box::new(InMemoryObjectStore::default()),
    ];
    for store in stores {
        let result = store.keep(b"nao sou imagem");
        assert!(
            matches!(result, Err(ObjectStoreError::Image(_))),
            "{result:?}"
        );
    }
    assert!(!folder.path().exists());
}
