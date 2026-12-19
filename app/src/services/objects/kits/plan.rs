//! O plano de uma pasta de kit: o que é objeto, o que é textura, grupo, nome e
//! tamanho. Puro: recebe os caminhos e o texto do `kit.json` já lidos.

use daidalos_core::document::{LightSource, ObjectSize};
use daidalos_core::library::TagName;

use super::manifest::{KitManifest, KitPixelsPerCell, MAX_NAME_CHARS, ManifestProblem};

/// Onde a imagem de um kit aparece no editor.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::{KitAssetKind, KitPlan};
///
/// let plan = KitPlan::from_folder("Gelo", &["texturas/laje.png".to_owned()], None);
/// assert_eq!(plan.entries[0].kind, KitAssetKind::Texture);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KitAssetKind {
    /// Vai para o painel Objetos.
    Object,
    /// Vai para a aba Textura.
    Texture,
}

/// Largura e altura do arquivo como o usuário o deixou, antes de reduzir.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::OriginalPixels;
///
/// let pixels = OriginalPixels { width: 400, height: 200 };
/// assert_eq!(pixels.width, 400);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OriginalPixels {
    /// Largura em pixels.
    pub width: u32,
    /// Altura em pixels.
    pub height: u32,
}

/// Uma imagem da pasta e o que o kit diz dela.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::KitPlan;
///
/// let plan = KitPlan::from_folder("Gelo", &["moveis/trono.png".to_owned()], None);
/// assert_eq!(plan.entries[0].name, "trono");
/// assert_eq!(plan.entries[0].group.as_deref(), Some("moveis"));
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct PlannedAsset {
    /// Caminho relativo à pasta do kit, com `/`, como chegou.
    pub path: String,
    /// Objeto ou textura.
    pub kind: KitAssetKind,
    /// Subpastas unidas por ` / `; `None` na raiz (e na raiz de `texturas/`).
    pub group: Option<String>,
    /// Nome do `kit.json`, ou o nome do arquivo sem extensão.
    pub name: String,
    /// Tamanho fixado pelo `kit.json` (só objeto).
    pub cells: Option<ObjectSize>,
    /// Luz de nascença (só objeto).
    pub light: Option<LightSource>,
    /// Bloqueio de luz de nascença (só objeto).
    pub blocks_light: bool,
    /// Tags de fábrica (só objeto).
    pub tags: Vec<TagName>,
}

/// O que uma pasta vira ao ser importada.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::KitPlan;
///
/// let plan = KitPlan::from_folder("Masmorra", &["leia-me.txt".to_owned()], None);
/// assert_eq!(plan.name, "Masmorra");
/// assert!(plan.entries.is_empty());
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct KitPlan {
    /// Nome do kit.
    pub name: String,
    /// As imagens: raiz primeiro, depois os grupos, por nome dentro de cada um.
    pub entries: Vec<PlannedAsset>,
    /// Por que o `kit.json` foi ignorado, quando foi.
    pub problem: Option<ManifestProblem>,
    pixels_per_cell: KitPixelsPerCell,
}

impl KitPlan {
    /// Monta o plano de uma pasta. `paths` são relativos a ela, com `/`; o que
    /// não é PNG, JPEG ou WebP, e o que está oculto, fica fora. `kit.json`
    /// inválido vale como ausente e vai em [`KitPlan::problem`].
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::services::KitPlan;
    ///
    /// let paths = ["trono.png".to_owned()];
    /// let plan = KitPlan::from_folder("Salão", &paths, Some("{,}"));
    /// assert_eq!(plan.name, "Salão");
    /// assert!(plan.problem.is_some());
    /// ```
    #[must_use]
    pub fn from_folder(folder_name: &str, paths: &[String], manifest: Option<&str>) -> Self {
        let (manifest, problem) = read_manifest(manifest);
        let images = paths.iter().filter_map(|path| classify(path));
        let mut entries: Vec<PlannedAsset> =
            images.map(|entry| with_rules(entry, &manifest)).collect();
        entries.sort_by_cached_key(sort_key);
        Self {
            name: manifest
                .name
                .unwrap_or_else(|| folder_kit_name(folder_name)),
            entries,
            problem,
            pixels_per_cell: manifest.pixels_per_cell,
        }
    }

    /// Pixels originais por célula que valem para o kit.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::services::KitPlan;
    ///
    /// assert_eq!(KitPlan::from_folder("Gelo", &[], None).pixels_per_cell().get(), 200);
    /// ```
    #[must_use]
    pub const fn pixels_per_cell(&self) -> KitPixelsPerCell {
        self.pixels_per_cell
    }

    /// Tamanho em células de um objeto do plano. Sem `celulas` no `kit.json`,
    /// sai dos pixels originais, levado para dentro de `0.1..=40` sem deformar;
    /// `None` quando a proporção não cabe na faixa ou um lado passa de 65535 px.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::services::{KitPlan, OriginalPixels};
    ///
    /// let plan = KitPlan::from_folder("Gelo", &["mesa.png".to_owned()], None);
    /// let pixels = OriginalPixels { width: 400, height: 200 };
    /// let size = plan.object_size(&plan.entries[0], pixels).ok_or("fits")?;
    /// assert_eq!((size.width(), size.height()), (2.0, 1.0));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn object_size(&self, entry: &PlannedAsset, pixels: OriginalPixels) -> Option<ObjectSize> {
        if entry.cells.is_some() {
            return entry.cells;
        }
        let per_cell = f32::from(self.pixels_per_cell.get());
        let width = f32::from(u16::try_from(pixels.width).ok()?) / per_cell;
        let height = f32::from(u16::try_from(pixels.height).ok()?) / per_cell;
        fitted_size(width, height)
    }
}

const MIN_CELLS: f32 = 0.1;
const MAX_CELLS: f32 = 40.0;

fn fitted_size(width: f32, height: f32) -> Option<ObjectSize> {
    let (short, long) = (width.min(height), width.max(height));
    if short <= 0.0 || long / short > MAX_CELLS / MIN_CELLS {
        return None;
    }
    let scale = if long > MAX_CELLS {
        MAX_CELLS / long
    } else if short < MIN_CELLS {
        MIN_CELLS / short
    } else {
        1.0
    };
    // O clamp só absorve o arredondamento do `f32` nas duas pontas.
    let side = |cells: f32| (cells * scale).clamp(MIN_CELLS, MAX_CELLS);
    ObjectSize::new(side(width), side(height)).ok()
}

fn read_manifest(text: Option<&str>) -> (KitManifest, Option<ManifestProblem>) {
    match text.map(KitManifest::parse) {
        None => (KitManifest::default(), None),
        Some(Ok(manifest)) => (manifest, None),
        Some(Err(problem)) => (KitManifest::default(), Some(problem)),
    }
}

fn folder_kit_name(folder_name: &str) -> String {
    let name = cut_name(folder_name);
    if name.is_empty() {
        return "Kit".to_owned();
    }
    name
}

fn cut_name(text: &str) -> String {
    let cut: String = text.trim().chars().take(MAX_NAME_CHARS).collect();
    cut.trim_end().to_owned()
}

/// A imagem com os padrões, antes do `kit.json`; `None` quando fica fora do plano.
fn classify(path: &str) -> Option<PlannedAsset> {
    let mut folders: Vec<&str> = path.split('/').collect();
    let file = folders.pop()?;
    if file.starts_with('.') || folders.iter().any(|folder| folder.starts_with('.')) {
        return None;
    }
    let (stem, extension) = file.rsplit_once('.')?;
    let extension = extension.to_ascii_lowercase();
    if !["png", "jpg", "jpeg", "webp"].contains(&extension.as_str()) {
        return None;
    }
    let texture = folders
        .first()
        .is_some_and(|folder| folder.eq_ignore_ascii_case("texturas"));
    let group = folders[usize::from(texture)..].join(" / ");
    Some(PlannedAsset {
        path: path.to_owned(),
        kind: if texture {
            KitAssetKind::Texture
        } else {
            KitAssetKind::Object
        },
        group: (!group.is_empty()).then_some(group),
        name: cut_name(stem),
        cells: None,
        light: None,
        blocks_light: false,
        tags: Vec::new(),
    })
}

fn with_rules(mut entry: PlannedAsset, manifest: &KitManifest) -> PlannedAsset {
    let name = match entry.kind {
        KitAssetKind::Texture => manifest.textures.get(&entry.path).cloned().flatten(),
        KitAssetKind::Object => {
            let rules = manifest.objects.get(&entry.path);
            let rules = rules.cloned().unwrap_or_default();
            entry.cells = rules.cells;
            entry.light = rules.light;
            entry.blocks_light = rules.blocks_light;
            entry.tags = rules.tags;
            rules.name
        }
    };
    if let Some(name) = name {
        entry.name = name;
    }
    entry
}

/// `None` ordena antes de `Some`: a raiz vem primeiro. O caminho desempata.
fn sort_key(entry: &PlannedAsset) -> (Option<String>, String, String) {
    let group = entry.group.as_deref().map(str::to_lowercase);
    (group, entry.name.to_lowercase(), entry.path.clone())
}

#[cfg(test)]
mod tests;
