use std::sync::atomic::{AtomicBool, Ordering};

use daidalos_core::document::ContentHash;
use daidalos_core::texture::{TextureImageError, check_texture_image};

use super::*;
use crate::services::objects::kits::InMemoryKitFolder;
use crate::services::{
    InMemoryKitStore, InMemoryObjectStore, InMemoryTextureStore, ManifestProblem,
};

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

fn hash_of(bytes: &[u8]) -> ContentHash {
    check_texture_image(bytes).expect("test png is valid").hash
}

#[derive(Default)]
struct Stores {
    objects: InMemoryObjectStore,
    textures: InMemoryTextureStore,
    kits: InMemoryKitStore,
}

impl Stores {
    fn ports<'a>(&'a self, folder: &'a InMemoryKitFolder) -> KitImportPorts<'a> {
        KitImportPorts {
            folder,
            objects: &self.objects,
            textures: &self.textures,
            kits: &self.kits,
        }
    }

    fn import(&self, folder: &InMemoryKitFolder) -> Result<KitSummary, KitImportError> {
        import_kit(&self.ports(folder), &AtomicBool::new(false), |_| {})
    }

    fn only_kit(&self) -> Kit {
        let mut kits = self.kits.list().expect("memory store lists");
        assert_eq!(kits.len(), 1);
        kits.remove(0)
    }
}

fn skipped(path: &str, reason: SkipReason) -> SkippedFile {
    SkippedFile {
        path: path.to_owned(),
        reason,
    }
}

#[test]
fn folder_with_two_objects_and_a_texture_becomes_one_kit() {
    let stores = Stores::default();
    let folder = InMemoryKitFolder::new("Gelo")
        .with_file("mesa.png", png(400, 200))
        .with_file("moveis/trono.png", png(200, 600))
        .with_file("texturas/laje.png", png(64, 64));
    let summary = stores.import(&folder).expect("three valid images");
    assert_eq!(summary.name, "Gelo");
    assert_eq!((summary.objects, summary.textures), (2, 1));
    assert_eq!((summary.reduced, summary.skipped.len()), (0, 0));
    let kit = stores.only_kit();
    let names: Vec<_> = kit
        .objects
        .iter()
        .map(|object| object.name.as_str())
        .collect();
    assert_eq!(names, ["mesa", "trono"]);
    assert_eq!(kit.objects[1].group.as_deref(), Some("moveis"));
    let laje = check_texture_image(&png(64, 64)).expect("valid");
    assert_eq!(kit.textures[0].hash, laje.hash);
    assert_eq!(kit.textures[0].average, laje.average);
}

#[test]
fn objects_stay_out_of_the_uploads_list_and_textures_go_to_their_store() {
    let stores = Stores::default();
    let (object, texture) = (png(400, 200), png(64, 64));
    let folder = InMemoryKitFolder::new("Gelo")
        .with_file("mesa.png", object.clone())
        .with_file("texturas/laje.png", texture.clone());
    stores.import(&folder).expect("valid images");
    assert_eq!(stores.objects.list(), Ok(vec![]));
    assert_eq!(stores.objects.load(&hash_of(&object)), Ok(Some(object)));
    assert_eq!(stores.textures.len(), 1);
    let kept = stores.textures.load(&hash_of(&texture));
    assert_eq!(kept, Ok(Some(texture)));
}

#[test]
fn manifest_rules_reach_the_kit_object() {
    let stores = Stores::default();
    let json =
        r#"{"nome":"Masmorra","objetos":{"pilar.png":{"celulas":[2,3],"bloqueia_luz":true}}}"#;
    let folder = InMemoryKitFolder::new("pasta")
        .with_file("kit.json", json.as_bytes().to_vec())
        .with_file("pilar.png", png(100, 100));
    let summary = stores.import(&folder).expect("valid");
    assert_eq!(summary.name, "Masmorra");
    let pillar = stores.only_kit().objects.remove(0);
    assert_eq!((pillar.size.width(), pillar.size.height()), (2.0, 3.0));
    assert!(pillar.blocks_light);
}

#[test]
fn big_image_is_reduced_and_sized_by_its_original_pixels() {
    let stores = Stores::default();
    let folder = InMemoryKitFolder::new("Gelo").with_file("ponte.png", png(4096, 400));
    let summary = stores.import(&folder).expect("reducible");
    assert_eq!(summary.reduced, 1);
    let bridge = stores.only_kit().objects.remove(0);
    assert_eq!((bridge.size.width(), bridge.size.height()), (20.48, 2.0));
    let kept = stores.objects.load(&bridge.hash).expect("readable");
    let kept = check_texture_image(&kept.expect("stored")).expect("fits");
    assert_eq!(kept.width, 2048);
}

#[test]
fn corrupt_image_is_skipped_and_the_others_enter() {
    let stores = Stores::default();
    let folder = InMemoryKitFolder::new("Gelo")
        .with_file("a.png", png(200, 200))
        .with_file("moveis/b.png", b"nao sou imagem".to_vec())
        .with_file("z.png", png(400, 400));
    let summary = stores.import(&folder).expect("two valid images");
    assert_eq!(summary.objects, 2);
    let reason = SkipReason::Image(TextureImageError::UnsupportedFormat);
    assert_eq!(summary.skipped, [skipped("moveis/b.png", reason)]);
}

#[test]
fn unreadable_file_is_skipped_with_the_read_reason() {
    let stores = Stores::default();
    let folder = InMemoryKitFolder::new("Gelo")
        .with_file("a.png", png(200, 200))
        .with_unreadable("b.png", "access denied");
    let summary = stores.import(&folder).expect("one valid image");
    let reason = SkipReason::Unreadable {
        reason: "access denied".to_owned(),
    };
    assert_eq!(summary.skipped, [skipped("b.png", reason)]);
}

#[test]
fn source_beyond_the_reducer_limit_is_skipped_with_its_dimensions() {
    let stores = Stores::default();
    let folder = InMemoryKitFolder::new("Gelo")
        .with_file("a.png", png(200, 200))
        .with_file("faixa.png", png(16385, 1));
    let summary = stores.import(&folder).expect("one valid image");
    let reason = SkipReason::SourceTooLarge {
        width: 16385,
        height: 1,
    };
    assert_eq!(summary.skipped, [skipped("faixa.png", reason)]);
}

#[test]
fn object_too_thin_for_the_cell_range_is_skipped_and_not_stored() {
    let stores = Stores::default();
    let thin = png(1000, 2);
    let folder = InMemoryKitFolder::new("Gelo")
        .with_file("a.png", png(200, 200))
        .with_file("fio.png", thin.clone());
    let summary = stores.import(&folder).expect("one valid image");
    let reason = SkipReason::Unplaceable {
        width: 1000,
        height: 2,
    };
    assert_eq!(summary.skipped, [skipped("fio.png", reason)]);
    assert_eq!(stores.objects.load(&hash_of(&thin)), Ok(None));
}

#[test]
fn invalid_manifest_imports_with_defaults_and_is_reported() {
    let stores = Stores::default();
    let folder = InMemoryKitFolder::new("Salão")
        .with_file("kit.json", b"{,}".to_vec())
        .with_file("mesa.png", png(400, 200));
    let summary = stores.import(&folder).expect("manifest is optional");
    assert_eq!(summary.name, "Salão");
    assert!(matches!(
        summary.manifest_problem,
        Some(ManifestProblem::Json { .. })
    ));
    assert_eq!(stores.only_kit().objects[0].size.width(), 2.0);
}

#[test]
fn manifest_that_is_not_utf8_is_reported_as_a_problem() {
    let stores = Stores::default();
    let folder = InMemoryKitFolder::new("Gelo")
        .with_file("kit.json", vec![0xFF, 0xFE, 0x00])
        .with_file("mesa.png", png(400, 200));
    let summary = stores.import(&folder).expect("manifest is optional");
    assert!(summary.manifest_problem.is_some());
}

#[test]
fn unreadable_manifest_imports_with_defaults_and_is_listed_as_skipped() {
    let stores = Stores::default();
    let folder = InMemoryKitFolder::new("Gelo")
        .with_unreadable("kit.json", "locked")
        .with_file("mesa.png", png(400, 200));
    let summary = stores.import(&folder).expect("manifest is optional");
    let reason = SkipReason::Unreadable {
        reason: "locked".to_owned(),
    };
    assert_eq!(summary.skipped, [skipped("kit.json", reason)]);
    assert_eq!(summary.manifest_problem, None);
}

#[test]
fn folder_without_images_is_refused_by_name() {
    let stores = Stores::default();
    let folder = InMemoryKitFolder::new("Notas").with_file("leia-me.txt", b"oi".to_vec());
    let expected = KitImportError::NoImages {
        folder: "Notas".to_owned(),
    };
    assert_eq!(stores.import(&folder), Err(expected));
    assert_eq!(stores.kits.list(), Ok(vec![]));
}

#[test]
fn folder_where_every_image_fails_is_refused_and_nothing_is_saved() {
    let stores = Stores::default();
    let folder = InMemoryKitFolder::new("Quebrado")
        .with_file("a.png", b"x".to_vec())
        .with_unreadable("b.png", "denied");
    let expected = KitImportError::NoImages {
        folder: "Quebrado".to_owned(),
    };
    assert_eq!(stores.import(&folder), Err(expected));
    assert_eq!(stores.kits.list(), Ok(vec![]));
}

fn folder_of(images: usize) -> InMemoryKitFolder {
    (0..images).fold(InMemoryKitFolder::new("Enorme"), |folder, index| {
        folder.with_file(&format!("{index}.png"), Vec::new())
    })
}

#[test]
fn more_than_the_limit_is_refused_before_reading_any_image() {
    let folder = folder_of(2001);
    let expected = KitImportError::TooManyImages {
        count: 2001,
        limit: 2000,
    };
    assert_eq!(Stores::default().import(&folder), Err(expected));
    assert_eq!(folder.reads(), 0);
}

#[test]
fn exactly_the_limit_is_read() {
    let folder = folder_of(2000);
    let _ = Stores::default().import(&folder);
    assert_eq!(folder.reads(), 2000);
}

#[test]
fn progress_counts_from_zero_to_the_total_without_going_back() {
    let stores = Stores::default();
    let folder = InMemoryKitFolder::new("Gelo")
        .with_file("a.png", png(200, 200))
        .with_file("b.png", b"quebrada".to_vec())
        .with_unreadable("c.png", "denied")
        .with_file("d.png", png(300, 300))
        .with_file("texturas/e.png", png(64, 64));
    let mut seen = Vec::new();
    let ports = stores.ports(&folder);
    import_kit(&ports, &AtomicBool::new(false), |progress| {
        assert_eq!(progress.name, "Gelo");
        seen.push((progress.done, progress.total));
    })
    .expect("some images are valid");
    assert_eq!(seen, [(0, 5), (1, 5), (2, 5), (3, 5), (4, 5), (5, 5)]);
}

fn import_cancelling_at(stores: &Stores, folder: &InMemoryKitFolder, at: usize) -> KitImportError {
    let cancel = AtomicBool::new(false);
    let ports = stores.ports(folder);
    import_kit(&ports, &cancel, |progress| {
        cancel.store(progress.done == at, Ordering::Relaxed);
    })
    .expect_err("cancelled")
}

#[test]
fn cancelling_after_the_second_image_stops_reading_and_keeps_the_index() {
    let stores = Stores::default();
    let before = Kit {
        name: "Gelo".to_owned(),
        objects: vec![],
        textures: vec![],
    };
    stores
        .kits
        .save(before.clone())
        .expect("memory store saves");
    let folder = InMemoryKitFolder::new("Gelo")
        .with_file("a.png", png(200, 200))
        .with_file("b.png", png(300, 300))
        .with_file("c.png", png(400, 400));
    let error = import_cancelling_at(&stores, &folder, 2);
    assert_eq!(error, KitImportError::Cancelled);
    assert_eq!(folder.reads(), 2);
    assert_eq!(stores.kits.list(), Ok(vec![before]));
}

#[test]
fn cancelling_after_the_last_image_still_does_not_save() {
    let stores = Stores::default();
    let folder = InMemoryKitFolder::new("Gelo").with_file("a.png", png(200, 200));
    let error = import_cancelling_at(&stores, &folder, 1);
    assert_eq!(error, KitImportError::Cancelled);
    assert_eq!(stores.kits.list(), Ok(vec![]));
}

#[test]
fn reimporting_with_one_file_less_leaves_only_the_current_ones() {
    let stores = Stores::default();
    let first = InMemoryKitFolder::new("Gelo")
        .with_file("a.png", png(200, 200))
        .with_file("b.png", png(300, 300));
    stores.import(&first).expect("valid");
    let second = InMemoryKitFolder::new("Gelo").with_file("b.png", png(300, 300));
    stores.import(&second).expect("valid");
    let names: Vec<_> = stores
        .only_kit()
        .objects
        .into_iter()
        .map(|object| object.name)
        .collect();
    assert_eq!(names, ["b"]);
}

struct CorruptKitStore;

fn corrupt() -> KitStoreError {
    KitStoreError::CorruptIndex {
        path: "kits/index.json".to_owned(),
        reason: "expected a list".to_owned(),
    }
}

impl KitStore for CorruptKitStore {
    fn list(&self) -> Result<Vec<Kit>, KitStoreError> {
        Err(corrupt())
    }

    fn save(&self, _kit: Kit) -> Result<(), KitStoreError> {
        Err(corrupt())
    }

    fn remove(&self, _name: &str) -> Result<(), KitStoreError> {
        Err(corrupt())
    }
}

#[test]
fn corrupt_index_fails_before_any_image_is_read_or_stored() {
    let stores = Stores::default();
    let image = png(200, 200);
    let folder = InMemoryKitFolder::new("Gelo").with_file("a.png", image.clone());
    let ports = KitImportPorts {
        kits: &CorruptKitStore,
        ..stores.ports(&folder)
    };
    let result = import_kit(&ports, &AtomicBool::new(false), |_| {});
    assert_eq!(result, Err(KitImportError::Index(corrupt())));
    assert_eq!(folder.reads(), 0);
    assert_eq!(stores.objects.load(&hash_of(&image)), Ok(None));
}

#[test]
fn folder_that_cannot_be_listed_fails_with_its_path() {
    let folder = InMemoryKitFolder::new("Sumiu").unlistable("not found");
    let error = Stores::default().import(&folder).expect_err("no listing");
    assert!(matches!(&error, KitImportError::Folder(_)), "{error}");
    assert!(error.to_string().contains("Sumiu"), "{error}");
}

struct FullDiskTextureStore;

impl TextureStore for FullDiskTextureStore {
    fn import(&self, _bytes: &[u8]) -> Result<TextureImage, TextureStoreError> {
        Err(TextureStoreError::Storage {
            path: "textures".to_owned(),
            reason: "disk full".to_owned(),
        })
    }

    fn load(&self, _hash: &ContentHash) -> Result<Option<Vec<u8>>, TextureStoreError> {
        Ok(None)
    }
}

#[test]
fn image_that_cannot_be_stored_aborts_the_import_without_saving() {
    let stores = Stores::default();
    let folder = InMemoryKitFolder::new("Gelo")
        .with_file("a.png", png(200, 200))
        .with_file("texturas/laje.png", png(64, 64));
    let ports = KitImportPorts {
        textures: &FullDiskTextureStore,
        ..stores.ports(&folder)
    };
    let error = import_kit(&ports, &AtomicBool::new(false), |_| {}).expect_err("disk full");
    assert!(
        matches!(&error, KitImportError::ImageStore { path, .. } if path == "texturas/laje.png")
    );
    assert!(error.to_string().contains("disk full"), "{error}");
    assert_eq!(stores.kits.list(), Ok(vec![]));
}

fn tagged_folder(tags: &str) -> InMemoryKitFolder {
    let json = format!(r#"{{"objetos":{{"pilar.png":{{"tags":{tags}}}}}}}"#);
    InMemoryKitFolder::new("Gelo")
        .with_file("kit.json", json.into_bytes())
        .with_file("pilar.png", png(100, 100))
}

fn imported_tags(stores: &Stores, tags: &str) -> Vec<String> {
    stores.import(&tagged_folder(tags)).expect("valid");
    let pillar = stores.only_kit().objects.remove(0);
    pillar.tags.into_iter().map(String::from).collect()
}

#[test]
fn manifest_tags_reach_the_kit_object_and_reimporting_replaces_them() {
    let stores = Stores::default();
    let first = imported_tags(&stores, r#"["pedra","ruína"]"#);
    assert_eq!(first, ["pedra", "ruína"]);
    assert_eq!(imported_tags(&stores, r#"["gelo"]"#), ["gelo"]);
}
