//! As camadas de Objetos no viewport. Cada imagem entra **uma vez** no
//! `<defs>`, como um `<image>` de 1×1, e cada objeto é um `<use>` cujo
//! `transform` o leva ao lugar, ao tamanho, ao giro e ao espelho. A definição
//! não muda com a câmera, então pan e zoom só mexem nos `<use>`. Imagem que
//! não está disponível vira um marcador tracejado com "?".

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use daidalos_core::document::{
    ContentHash, LayerId, MapDocument, ObjectId, ObjectRef, PlacedObject, Tint,
};
use daidalos_core::geometry::WorldRect;
use dioxus::prelude::*;

use super::texture_defs::data_uri;
use crate::editor::camera::{Camera, CameraError};
use crate::services::{ObjectPack, ObjectStore};

mod tint_filter;

pub(super) use tint_filter::{TintFilter, TintFilterDef};

/// Uma camada de Objetos já na tela: a opacidade e os objetos que tocam a
/// vista, na ordem de desenho.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct ObjectLayerSvg {
    pub(super) id: LayerId,
    pub(super) opacity: f32,
    pub(super) objects: Vec<ObjectSvg>,
}

/// Um objeto na tela.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum ObjectSvg {
    /// `<use>` da imagem `image`, que ocupa 1×1 antes do `transform`.
    Placed {
        id: ObjectId,
        image: String,
        transform: String,
        /// O id do `<filter>` da tinta; sem tinta, `None`.
        filter: Option<String>,
    },
    /// A imagem não está disponível: a caixa do objeto, centrada na origem do
    /// `transform` (sem escala, para o tracejado e o "?" não esticarem).
    Missing {
        id: ObjectId,
        transform: String,
        width: f32,
        height: f32,
    },
}

/// A definição de uma imagem no `<defs>`.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct ObjectImage {
    pub(super) id: String,
    pub(super) href: Rc<str>,
}

/// Imagens já codificadas em `data:`, guardadas entre os redesenhos (o arquivo
/// é imutável pelo hash; só o que existe entra).
#[derive(Debug, Default, Clone)]
pub(super) struct ObjectDataCache {
    images: Rc<RefCell<HashMap<String, Rc<str>>>>,
}

/// Junta as imagens que os objetos da vista usam, sem repetir.
pub(super) struct ObjectDefs<'a> {
    store: Option<&'a dyn ObjectStore>,
    cache: &'a ObjectDataCache,
    images: Vec<ObjectImage>,
    filters: Vec<TintFilter>,
    defined: HashSet<String>,
    absent: HashSet<String>,
}

impl<'a> ObjectDefs<'a> {
    /// `store` lê os objetos importados (sem ele, só o set embutido).
    pub(super) fn new(store: Option<&'a dyn ObjectStore>, cache: &'a ObjectDataCache) -> Self {
        Self {
            store,
            cache,
            images: Vec::new(),
            filters: Vec::new(),
            defined: HashSet::new(),
            absent: HashSet::new(),
        }
    }

    /// As imagens e os filtros de tinta usados, na ordem em que apareceram.
    pub(super) fn into_parts(self) -> (Vec<ObjectImage>, Vec<TintFilter>) {
        (self.images, self.filters)
    }

    /// O id do filtro da tinta, definido uma vez por tinta.
    fn filter_of(&mut self, tint: Tint) -> String {
        let id = tint_filter::filter_id(tint);
        if !self.filters.iter().any(|filter| filter.id == id) {
            self.filters.push(TintFilter::new(tint));
        }
        id
    }

    /// O id da definição da imagem; `None` quando ela não está disponível.
    fn image_of(&mut self, asset: &ObjectRef) -> Option<String> {
        let id = image_id(asset);
        if self.defined.contains(&id) {
            return Some(id);
        }
        if self.absent.contains(&id) {
            return None;
        }
        let Some(href) = self.href_of(&id, asset) else {
            self.absent.insert(id);
            return None;
        };
        self.defined.insert(id.clone());
        self.images.push(ObjectImage {
            id: id.clone(),
            href,
        });
        Some(id)
    }

    fn href_of(&self, id: &str, asset: &ObjectRef) -> Option<Rc<str>> {
        if let Some(found) = self.cache.images.borrow().get(id) {
            return Some(Rc::clone(found));
        }
        let href: Rc<str> = data_uri(&self.bytes_of(asset)?).into();
        let mut images = self.cache.images.borrow_mut();
        images.insert(id.to_owned(), Rc::clone(&href));
        Some(href)
    }

    fn bytes_of(&self, asset: &ObjectRef) -> Option<Vec<u8>> {
        match asset {
            ObjectRef::Builtin { id } => {
                ObjectPack::find(id.as_str()).map(|object| object.bytes.to_vec())
            }
            ObjectRef::Upload { hash } => self.stored_bytes(hash),
        }
    }

    fn stored_bytes(&self, hash: &ContentHash) -> Option<Vec<u8>> {
        let loaded = self.store?.load(hash);
        loaded.unwrap_or_else(|error| {
            tracing::warn!(%error, "object cache unreadable; drawing the missing marker");
            None
        })
    }
}

fn image_id(asset: &ObjectRef) -> String {
    match asset {
        ObjectRef::Builtin { id } => format!("obj-b-{}", id.as_str()),
        ObjectRef::Upload { hash } => format!("obj-u-{}", hash.as_str()),
    }
}

/// As camadas de Objetos **visíveis** que têm algum objeto tocando `view`.
///
/// # Errors
///
/// [`CameraError::World`] quando um objeto sai do mundo representável.
pub(super) fn object_layers(
    camera: Camera,
    view: WorldRect,
    document: &MapDocument,
    defs: &mut ObjectDefs<'_>,
) -> Result<Vec<ObjectLayerSvg>, CameraError> {
    let mut layers = Vec::new();
    for layer in document.layers().iter().filter(|layer| layer.visible()) {
        let seen = layer
            .objects()
            .iter()
            .filter(|object| object.bounds().intersects(view));
        let objects = seen
            .map(|object| object_svg(camera, object, defs))
            .collect::<Result<Vec<_>, _>>()?;
        if objects.is_empty() {
            continue;
        }
        layers.push(ObjectLayerSvg {
            id: layer.id(),
            opacity: layer.opacity().get(),
            objects,
        });
    }
    Ok(layers)
}

pub(super) fn object_svg(
    camera: Camera,
    object: &PlacedObject,
    defs: &mut ObjectDefs<'_>,
) -> Result<ObjectSvg, CameraError> {
    let center = camera.world_to_screen(object.position)?;
    let pixels = object.scale.get() * camera.zoom().get();
    let (width, height) = (object.size.width() * pixels, object.size.height() * pixels);
    let degrees = object.rotation.degrees();
    let placed = format!("translate({} {}) rotate({degrees})", center.x(), center.y());
    let Some(image) = defs.image_of(&object.asset) else {
        return Ok(ObjectSvg::Missing {
            id: object.id,
            transform: placed,
            width,
            height,
        });
    };
    let across = if object.flip_x { -width } else { width };
    let down = if object.flip_y { -height } else { height };
    Ok(ObjectSvg::Placed {
        id: object.id,
        image,
        transform: format!("{placed} scale({across} {down}) translate(-0.5 -0.5)"),
        filter: object.tint.map(|tint| defs.filter_of(tint)),
    })
}

/// A definição de uma imagem: 1×1, esticada pelo `transform` de cada `<use>`.
#[component]
pub(super) fn ObjectImageDef(image: ObjectImage) -> Element {
    let href = image.href.to_string();
    rsx! {
        image { id: image.id, href, width: "1", height: "1", "preserveAspectRatio": "none" }
    }
}

/// O `g.map-layer` de uma camada de Objetos.
#[component]
pub(super) fn ObjectGroup(layer: ObjectLayerSvg) -> Element {
    rsx! {
        g { class: "map-layer", opacity: "{layer.opacity}",
            for object in layer.objects {
                match object {
                    ObjectSvg::Placed { id, image, transform, filter } => rsx! {
                        r#use {
                            key: "{id}",
                            href: "#{image}",
                            transform,
                            "filter": filter.map(|filter| format!("url(#{filter})")),
                        }
                    },
                    ObjectSvg::Missing { id, transform, width, height } => rsx! {
                        MissingObject { key: "{id}", transform, width, height }
                    },
                }
            }
        }
    }
}

#[component]
fn MissingObject(transform: String, width: f32, height: f32) -> Element {
    let (x, y) = (-width / 2.0, -height / 2.0);
    let font_size = width.min(height) * 0.45;
    rsx! {
        g { transform, "data-object-missing": "true",
            rect {
                class: "object-missing__box",
                x: "{x}",
                y: "{y}",
                width: "{width}",
                height: "{height}",
            }
            text {
                class: "object-missing__mark",
                text_anchor: "middle",
                dominant_baseline: "central",
                font_size: "{font_size}",
                "?"
            }
        }
    }
}

#[cfg(test)]
mod tests;
