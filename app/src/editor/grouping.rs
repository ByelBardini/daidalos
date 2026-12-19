//! A regra de grupo da Selecionar, sem UI: a unidade do clique é o grupo, o
//! duplo clique pega o item, e agrupar e desagrupar são um `Replace*` só.
//! Formas, paredes e objetos da mesma camada; luzes e notas não agrupam.

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{
    AreaFill, GroupId, Layer, LayerId, ObjectId, PlacedObject, ShapeId, Wall, WallId,
};
use daidalos_core::geometry::WorldPoint;

use crate::editor::map_editing::MapEditing;
use crate::editor::selection_gesture::LayerSelection;
use crate::editor::wall_selection::{WallPick, WallSelection, pick_at};
use crate::services::IdSource;

#[cfg(test)]
mod tests;

/// O que pode pertencer a um grupo.
pub(crate) trait Member: Clone + 'static {
    type Id: Copy + PartialEq + 'static;
    fn key(&self) -> Self::Id;
    fn membership(&self) -> Option<GroupId>;
    fn regroup(&self, group: Option<GroupId>) -> Self;
    fn of_layer(layer: &Layer) -> &[Self];
    fn selected(editing: &MapEditing) -> &[Self::Id];
    fn replacing(layer: LayerId, items: Vec<Self>) -> EditCommand;
}

impl Member for AreaFill {
    type Id = ShapeId;
    fn key(&self) -> ShapeId {
        self.id()
    }
    fn membership(&self) -> Option<GroupId> {
        self.group()
    }
    fn regroup(&self, group: Option<GroupId>) -> Self {
        self.with_group(group)
    }
    fn of_layer(layer: &Layer) -> &[Self] {
        layer.shapes()
    }
    fn selected(editing: &MapEditing) -> &[ShapeId] {
        editing.selection()
    }
    fn replacing(layer: LayerId, shapes: Vec<Self>) -> EditCommand {
        EditCommand::ReplaceShapes { layer, shapes }
    }
}

impl Member for Wall {
    type Id = WallId;
    fn key(&self) -> WallId {
        self.id()
    }
    fn membership(&self) -> Option<GroupId> {
        self.group()
    }
    fn regroup(&self, group: Option<GroupId>) -> Self {
        self.with_group(group)
    }
    fn of_layer(layer: &Layer) -> &[Self] {
        layer.walls()
    }
    fn selected(editing: &MapEditing) -> &[WallId] {
        &editing.wall_selection().walls
    }
    fn replacing(layer: LayerId, walls: Vec<Self>) -> EditCommand {
        EditCommand::ReplaceWalls { layer, walls }
    }
}

impl Member for PlacedObject {
    type Id = ObjectId;
    fn key(&self) -> ObjectId {
        self.id
    }
    fn membership(&self) -> Option<GroupId> {
        self.group
    }
    fn regroup(&self, group: Option<GroupId>) -> Self {
        Self {
            group,
            ..self.clone()
        }
    }
    fn of_layer(layer: &Layer) -> &[Self] {
        layer.objects()
    }
    fn selected(editing: &MapEditing) -> &[ObjectId] {
        editing.object_selection()
    }
    fn replacing(layer: LayerId, objects: Vec<Self>) -> EditCommand {
        EditCommand::ReplaceObjects { layer, objects }
    }
}

/// A unidade do clique em `hit`: o grupo dele, ou só ele.
pub(crate) fn members<T: Member>(items: &[T], hit: T::Id) -> Vec<T::Id> {
    let item = items.iter().find(|item| item.key() == hit);
    let Some(group) = item.and_then(T::membership) else {
        return vec![hit];
    };
    let of_group = items.iter().filter(|item| item.membership() == Some(group));
    of_group.map(T::key).collect()
}

/// `ids` mais os colegas de grupo de cada um, sem repetir.
pub(crate) fn whole<T: Member>(items: &[T], ids: Vec<T::Id>) -> Vec<T::Id> {
    let mut all = ids.clone();
    for mate in ids.into_iter().flat_map(|id| members(items, id)) {
        if !all.contains(&mate) {
            all.push(mate);
        }
    }
    all
}

/// A seleção depois do clique em `hit`; `None` quando ela não muda. Com Shift
/// a unidade inteira entra ou sai.
pub(crate) fn clicked<T: Member>(
    items: &[T],
    selected: &[T::Id],
    hit: T::Id,
    shift: bool,
) -> Option<Vec<T::Id>> {
    let had = selected.contains(&hit);
    if !shift {
        return (!had).then(|| members(items, hit));
    }
    let unit = members(items, hit);
    let kept = selected.iter().copied().filter(|id| !unit.contains(id));
    let mut next: Vec<T::Id> = kept.collect();
    if !had {
        next.extend(unit);
    }
    Some(next)
}

/// O duplo clique em `point`: num membro de grupo, seleciona só ele; `false`
/// quando não há o que isolar (e a parede pode dividir o segmento). `margin`
/// é a folga do clique na parede, em células.
pub(crate) fn isolate_at(editing: &mut MapEditing, point: WorldPoint, margin: f32) -> bool {
    match pick_at(editing.active_walls(), point, margin) {
        Some(WallPick::Wall(id)) => return isolate_wall(editing, id),
        Some(WallPick::Opening(_)) => return false,
        None => {}
    }
    let mut objects = editing.active_objects().iter().rev();
    if let Some(id) = objects
        .find(|object| object.contains(point))
        .map(Member::key)
    {
        let only = alone::<PlacedObject>(editing, id);
        return only.map(|ids| editing.select_objects(ids)).is_some();
    }
    let shapes = LayerSelection {
        shapes: active::<AreaFill>(editing),
        selected: editing.selection(),
    };
    let only = shapes
        .topmost_at(point)
        .and_then(|id| alone::<AreaFill>(editing, id));
    only.map(|ids| editing.select(ids)).is_some()
}

/// A parede não é item isolado quando há abertura selecionada junto.
fn isolate_wall(editing: &mut MapEditing, id: WallId) -> bool {
    let opening_too = !editing.wall_selection().openings.is_empty();
    let grouped = members(editing.active_walls(), id).len() >= 2;
    let only = WallSelection {
        walls: vec![id],
        openings: Vec::new(),
    };
    if !grouped || (*editing.wall_selection() == only && !opening_too) {
        return false;
    }
    editing.select_walls(only);
    true
}

/// `[hit]`, quando ele é de um grupo e a seleção ainda não é só ele.
fn alone<T: Member>(editing: &MapEditing, hit: T::Id) -> Option<Vec<T::Id>> {
    let grouped = members(active::<T>(editing), hit).len() >= 2;
    (grouped && T::selected(editing) != [hit]).then(|| vec![hit])
}

/// Os itens do tipo `T` na camada ativa.
fn active<T: Member>(editing: &MapEditing) -> &[T] {
    let layer = editing.active_layer();
    let layer = layer.and_then(|id| editing.document().layer(id));
    layer.map_or(&[], T::of_layer)
}

fn chosen<T: Member>(editing: &MapEditing) -> impl Iterator<Item = &T> {
    let selected = T::selected(editing);
    let items = active::<T>(editing).iter();
    items.filter(move |item| selected.contains(&item.key()))
}

/// O grupo, quando a seleção da camada ativa é exatamente ele inteiro (2+).
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::grouping::selected_group;
/// use daidalos_app::editor::map_editing::MapEditing;
/// use daidalos_core::document::{DocumentName, MapDocument};
///
/// let editing = MapEditing::new(MapDocument::new(DocumentName::new("Cripta")?));
/// assert_eq!(selected_group(&editing), None);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[must_use]
pub fn selected_group(editing: &MapEditing) -> Option<GroupId> {
    if !editing.wall_selection().openings.is_empty() {
        return None;
    }
    exact::<AreaFill>(editing)
        .or_else(|| exact::<Wall>(editing))
        .or_else(|| exact::<PlacedObject>(editing))
}

fn exact<T: Member>(editing: &MapEditing) -> Option<GroupId> {
    let count = chosen::<T>(editing).count();
    let group = chosen::<T>(editing).next()?.membership()?;
    let same = |item: &&T| item.membership() == Some(group);
    let whole = chosen::<T>(editing).all(|item| same(&item));
    let size = active::<T>(editing).iter().filter(same).count();
    (count >= 2 && whole && size == count).then_some(group)
}

/// Junta num grupo novo as 2+ formas, paredes ou objetos selecionados; `None`
/// com menos de 2 ou quando eles já são um grupo inteiro.
///
/// # Examples
///
/// ```
/// use std::sync::Arc;
///
/// use daidalos_app::editor::grouping::group_command;
/// use daidalos_app::editor::map_editing::MapEditing;
/// use daidalos_app::services::UuidV7IdSource;
/// use daidalos_core::document::{DocumentName, MapDocument};
///
/// let editing = MapEditing::new(MapDocument::new(DocumentName::new("Cripta")?));
/// assert_eq!(group_command(&editing, &UuidV7IdSource), None);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[must_use]
pub fn group_command(editing: &MapEditing, ids: &dyn IdSource) -> Option<EditCommand> {
    if selected_group(editing).is_some() {
        return None;
    }
    joined::<AreaFill>(editing, ids)
        .or_else(|| joined::<Wall>(editing, ids))
        .or_else(|| joined::<PlacedObject>(editing, ids))
}

fn joined<T: Member>(editing: &MapEditing, ids: &dyn IdSource) -> Option<EditCommand> {
    let layer = editing.active_layer()?;
    chosen::<T>(editing).nth(1)?;
    let group = Some(ids.group_id());
    let items = chosen::<T>(editing).map(|item| item.regroup(group));
    Some(T::replacing(layer, items.collect()))
}

/// Solta todos os membros dos grupos que a seleção toca; `None` sem grupo.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::grouping::ungroup_command;
/// use daidalos_app::editor::map_editing::MapEditing;
/// use daidalos_core::document::{DocumentName, MapDocument};
///
/// let editing = MapEditing::new(MapDocument::new(DocumentName::new("Cripta")?));
/// assert_eq!(ungroup_command(&editing), None);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[must_use]
pub fn ungroup_command(editing: &MapEditing) -> Option<EditCommand> {
    freed::<AreaFill>(editing)
        .or_else(|| freed::<Wall>(editing))
        .or_else(|| freed::<PlacedObject>(editing))
}

fn freed<T: Member>(editing: &MapEditing) -> Option<EditCommand> {
    let layer = editing.active_layer()?;
    let touched: Vec<GroupId> = chosen::<T>(editing).filter_map(T::membership).collect();
    let inside = |item: &&T| {
        item.membership()
            .is_some_and(|group| touched.contains(&group))
    };
    let members = active::<T>(editing).iter().filter(inside);
    let items: Vec<T> = members.map(|item| item.regroup(None)).collect();
    (!items.is_empty()).then(|| T::replacing(layer, items))
}
