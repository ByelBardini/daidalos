//! Quais tags valem para um objeto: as do usuário ou as do kit.

use std::collections::{BTreeMap, HashMap, HashSet};

use daidalos_core::document::ObjectRef;
use daidalos_core::library::TagName;

use super::super::Kit;

/// As tags que o usuário gravou, por objeto. Entrada vazia é uma escolha: o
/// objeto fica sem tag mesmo que o kit declare alguma.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::{AssetTagStore, InMemoryAssetTagStore};
/// use daidalos_core::document::{ObjectAssetId, ObjectRef};
/// use daidalos_core::library::TagName;
///
/// let barrel = ObjectRef::Builtin { id: ObjectAssetId::new("barril")? };
/// let store = InMemoryAssetTagStore::default();
/// store.set(&barrel, vec![TagName::new("madeira")?])?;
/// assert_eq!(store.all()?.effective(&barrel, &[]), [TagName::new("madeira")?]);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AssetTags {
    entries: HashMap<ObjectRef, Vec<TagName>>,
}

/// Uma tag em uso e em quantos objetos ela vale.
///
/// # Examples
///
/// ```
/// use daidalos_app::services::TagCount;
/// use daidalos_core::library::TagName;
///
/// let wood = TagCount { name: TagName::new("madeira")?, objects: 3 };
/// assert_eq!(wood.objects, 3);
/// # Ok::<(), daidalos_core::library::TagNameError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagCount {
    /// A grafia da primeira ocorrência.
    pub name: TagName,
    /// Quantos objetos distintos a têm.
    pub objects: usize,
}

impl AssetTags {
    /// As tags que valem para o objeto: a entrada do usuário, mesmo vazia; sem
    /// ela, as do primeiro kit da lista que tem a imagem.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::services::AssetTags;
    /// use daidalos_core::document::{ObjectAssetId, ObjectRef};
    ///
    /// let barrel = ObjectRef::Builtin { id: ObjectAssetId::new("barril")? };
    /// assert!(AssetTags::default().effective(&barrel, &[]).is_empty());
    /// # Ok::<(), daidalos_core::document::ObjectError>(())
    /// ```
    #[must_use]
    pub fn effective<'a>(&'a self, asset: &ObjectRef, kits: &'a [Kit]) -> &'a [TagName] {
        if let Some(chosen) = self.entries.get(asset) {
            return chosen;
        }
        let ObjectRef::Upload { hash } = asset else {
            return &[];
        };
        let mut objects = kits.iter().flat_map(|kit| &kit.objects);
        let declared = objects.find(|object| object.hash == *hash);
        declared.map_or(&[], |object| object.tags.as_slice())
    }

    /// As tags em uso, em ordem alfabética sem caixa. `listed` são os objetos do
    /// set e os importados; os dos `kits` entram sozinhos, e cada objeto conta
    /// uma vez.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_app::services::AssetTags;
    ///
    /// assert!(AssetTags::default().in_use([], &[]).is_empty());
    /// ```
    #[must_use]
    pub fn in_use(
        &self,
        listed: impl IntoIterator<Item = ObjectRef>,
        kits: &[Kit],
    ) -> Vec<TagCount> {
        let objects = kits.iter().flat_map(|kit| &kit.objects);
        let from_kits = objects.map(|object| ObjectRef::Upload {
            hash: object.hash.clone(),
        });
        let mut seen = HashSet::new();
        let mut counts = BTreeMap::new();
        for asset in listed.into_iter().chain(from_kits) {
            if !seen.insert(asset.clone()) {
                continue;
            }
            for name in self.effective(&asset, kits) {
                let found = counts.entry(name.folded()).or_insert_with(|| TagCount {
                    name: name.clone(),
                    objects: 0,
                });
                found.objects += 1;
            }
        }
        counts.into_values().collect()
    }

    pub(super) fn put(&mut self, asset: ObjectRef, tags: Vec<TagName>) {
        self.entries.insert(asset, tags);
    }

    pub(super) fn entries(&self) -> impl Iterator<Item = (&ObjectRef, &Vec<TagName>)> {
        self.entries.iter()
    }
}
