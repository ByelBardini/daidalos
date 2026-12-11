use daidalos_api::folders::FolderSummary;
use daidalos_api::library::{MapId, TagId, UnixMillis};
use daidalos_api::maps::MapPreview;
use daidalos_core::document::{DocumentName, MapDocument};
use daidalos_core::library::{FolderName, TagName};

use super::*;

fn folder(id: &str, parent: Option<&str>) -> FolderSummary {
    FolderSummary {
        id: FolderId::new(id),
        parent_id: parent.map(FolderId::new),
        name: FolderName::new(id).unwrap(),
        map_count: 0,
        folder_count: 0,
    }
}

fn map(id: &str, folder: Option<&str>) -> MapSummary {
    let name = DocumentName::new(id).unwrap();
    MapSummary {
        id: MapId::new(id),
        preview: MapPreview::of(&MapDocument::new(name.clone())),
        name,
        folder_id: folder.map(FolderId::new),
        doc_version: 1,
        created_at: UnixMillis::new(0),
        updated_at: UnixMillis::new(0),
        tags: Vec::new(),
    }
}

fn tag(id: &str, name: &str) -> TagSummary {
    TagSummary {
        id: TagId::new(id),
        name: TagName::new(name).unwrap(),
        map_count: 1,
    }
}

/// A → B → C, com A dentro de `a_parent`; D e E na raiz.
fn tree(a_parent: Option<&str>) -> Vec<FolderSummary> {
    vec![
        folder("D", None),
        folder("A", a_parent),
        folder("B", Some("A")),
        folder("C", Some("B")),
        folder("E", None),
    ]
}

fn contents(folders: Vec<FolderSummary>, maps: Vec<MapSummary>) -> LibraryContents {
    LibraryContents {
        folders: FolderListResponse {
            folders,
            root_map_count: 0,
        },
        tags: vec![tag("t1", "masmorra")],
        listing: LibraryListing::Maps(maps),
    }
}

fn place(id: &str) -> LibraryPlace {
    LibraryPlace::Folder(Some(FolderId::new(id)))
}

/// A vista pronta em `at`, com as pastas e os mapas dados.
fn ready_at(at: LibraryPlace, folders: Vec<FolderSummary>, maps: Vec<MapSummary>) -> LibraryView {
    let (opened, _) = LibraryView::default().go_to(at);
    let (ready, _) = opened.on_fetched(&opened.fetch_request(), Ok(contents(folders, maps)));
    ready
}

fn fetch_of(view: &LibraryView) -> Vec<LibraryEffect> {
    vec![LibraryEffect::Fetch(view.fetch_request())]
}

#[test]
fn going_to_a_folder_waits_and_asks_for_its_contents() {
    let (view, effects) = LibraryView::default().go_to(place("A"));
    assert_eq!(view.load, LoadState::Loading);
    let request = FetchRequest {
        place: place("A"),
        sort: MapSort::Edited,
    };
    assert_eq!(effects, vec![LibraryEffect::Fetch(request)]);
}

#[test]
fn fetched_contents_show_ready() {
    let view = ready_at(place("A"), tree(None), vec![map("m1", Some("A"))]);
    assert_eq!(view.load, LoadState::Ready);
    assert_eq!(view.maps, vec![map("m1", Some("A"))]);
    assert_eq!(view.folders.folders.len(), 5);
    assert_eq!(view.tags, vec![tag("t1", "masmorra")]);
}

#[test]
fn answer_for_a_place_left_behind_is_ignored() {
    let (at_a, _) = LibraryView::default().go_to(place("A"));
    let (at_trash, _) = at_a.go_to(LibraryPlace::Trash);
    let late = Ok(contents(tree(None), vec![map("m1", Some("A"))]));
    let (view, _) = at_trash.on_fetched(&at_a.fetch_request(), late);
    assert_eq!(view, at_trash);
}

#[test]
fn failed_fetch_shows_the_failure() {
    let (opened, _) = LibraryView::default().go_to(place("A"));
    let (view, _) = opened.on_fetched(&opened.fetch_request(), Err(LibraryFailure::Storage));
    assert_eq!(view.load, LoadState::Failed(LibraryFailure::Storage));
}

#[test]
fn trash_listing_fills_the_trash() {
    let (opened, _) = LibraryView::default().go_to(LibraryPlace::Trash);
    let mut fetched = contents(Vec::new(), Vec::new());
    fetched.listing = LibraryListing::Trash(Vec::new());
    let (view, _) = opened.on_fetched(&opened.fetch_request(), Ok(fetched));
    assert_eq!(view.load, LoadState::Ready);
    assert_eq!(view.trash, []);
}

#[test]
fn empty_search_returns_to_the_place_before_the_search() {
    let at_a = ready_at(place("A"), tree(None), Vec::new());
    let (first, _) = at_a.search("crip");
    let (second, _) = first.search("cripta");
    let (back, effects) = second.search("   ");
    assert_eq!(back.place, place("A"));
    assert_eq!(effects, fetch_of(&back));
}

#[test]
fn search_text_goes_to_search_and_fetches() {
    let (view, effects) = LibraryView::default().search("  cripta ");
    let text = SearchText::new("cripta").unwrap();
    assert_eq!(view.place, LibraryPlace::Search(text));
    assert_eq!(effects, fetch_of(&view));
}

#[test]
fn blank_search_outside_a_search_changes_nothing() {
    let at_a = ready_at(place("A"), tree(None), Vec::new());
    let (view, effects) = at_a.search("");
    assert_eq!(view, at_a);
    assert_eq!(effects, []);
}

#[test]
fn sort_change_refetches_in_the_new_order() {
    let at_a = ready_at(place("A"), tree(None), Vec::new());
    let (view, effects) = at_a.set_sort(MapSort::Name);
    assert_eq!(view.sort, MapSort::Name);
    assert_eq!(effects, fetch_of(&view));
}

#[test]
fn failed_action_warns_and_leaves_the_grid_alone() {
    let ready = ready_at(place("A"), tree(None), vec![map("m1", Some("A"))]);
    let failed = Err(LibraryFailure::Storage);
    let (view, effects) = ready.on_action_done(LibraryAction::DuplicateMap, failed);
    let notice = LibraryNotice::ActionFailed {
        action: LibraryAction::DuplicateMap,
        failure: LibraryFailure::Storage,
    };
    assert_eq!(view.notice, Some(notice));
    assert_eq!(view.maps, ready.maps);
    assert_eq!(effects, []);
}

#[test]
fn successful_action_reloads_and_clears_the_notice() {
    let ready = ready_at(place("A"), tree(None), Vec::new());
    let (warned, _) = ready.on_action_done(LibraryAction::TrashItem, Err(LibraryFailure::Storage));
    let (view, effects) = warned.on_action_done(LibraryAction::TrashItem, Ok(ActionOutcome::Done));
    assert_eq!(view.notice, None);
    assert_eq!(view.load, LoadState::Ready);
    assert_eq!(effects, fetch_of(&view));
}

#[test]
fn version_conflict_warns_and_reloads() {
    let ready = ready_at(place("A"), tree(None), vec![map("m1", Some("A"))]);
    let stale = Err(LibraryFailure::VersionConflict);
    let (view, effects) = ready.on_action_done(LibraryAction::RenameMap, stale);
    assert_eq!(view.notice, Some(LibraryNotice::VersionConflict));
    assert_eq!(effects, fetch_of(&view));
}

#[test]
fn restore_to_root_warns_with_name_and_origin() {
    let outcome = ActionOutcome::RestoredToRoot {
        name: String::from("Ponte de Tser"),
        origin: Some(String::from("Estradas")),
    };
    let (view, _) = LibraryView::default().on_action_done(LibraryAction::Restore, Ok(outcome));
    let notice = LibraryNotice::RestoredToRoot {
        name: String::from("Ponte de Tser"),
        origin: Some(String::from("Estradas")),
    };
    assert_eq!(view.notice, Some(notice));
}

#[test]
fn going_elsewhere_clears_the_notice() {
    let ready = ready_at(place("A"), tree(None), Vec::new());
    let (warned, _) = ready.on_action_done(LibraryAction::SetTags, Err(LibraryFailure::Storage));
    let (view, _) = warned.go_to(LibraryPlace::Trash);
    assert_eq!(view.notice, None);
}

fn labels(crumbs: &[Crumb]) -> Vec<CrumbLabel> {
    crumbs.iter().map(|crumb| crumb.label.clone()).collect()
}

fn folder_label(name: &str) -> CrumbLabel {
    CrumbLabel::Folder(FolderName::new(name).unwrap())
}

#[test]
fn breadcrumb_of_a_nested_folder_climbs_to_the_library() {
    let view = ready_at(place("C"), tree(None), Vec::new());
    let crumbs = breadcrumb(&view);
    let expected = vec![
        CrumbLabel::Library,
        folder_label("A"),
        folder_label("B"),
        folder_label("C"),
    ];
    assert_eq!(labels(&crumbs), expected);
    assert_eq!(crumbs[1].place, place("A"));
}

#[test]
fn breadcrumb_of_a_tag_names_the_tag() {
    let view = ready_at(LibraryPlace::Tag(TagId::new("t1")), tree(None), Vec::new());
    let tag_label = CrumbLabel::Tag(TagName::new("masmorra").unwrap());
    assert_eq!(
        labels(&breadcrumb(&view)),
        vec![CrumbLabel::Library, tag_label]
    );
}

#[test]
fn folder_path_of_an_unknown_folder_is_only_the_library() {
    let view = ready_at(place("A"), tree(None), Vec::new());
    let path = folder_path(&view, Some(&FolderId::new("sumiu")));
    assert_eq!(labels(&path), vec![CrumbLabel::Library]);
}

#[test]
fn subfolders_are_the_children_of_the_open_folder() {
    let view = ready_at(place("A"), tree(None), Vec::new());
    let names: Vec<&str> = subfolders(&view)
        .iter()
        .map(|summary| summary.id.as_str())
        .collect();
    assert_eq!(names, vec!["B"]);
}

fn enabled_by_folder(targets: &[MoveTarget]) -> Vec<(Option<&str>, bool)> {
    fn entry(target: &MoveTarget) -> (Option<&str>, bool) {
        (target.folder.as_ref().map(FolderId::as_str), target.enabled)
    }
    targets.iter().map(entry).collect()
}

#[test]
fn moving_a_folder_disables_itself_its_descendants_and_where_it_is() {
    let view = ready_at(place("D"), tree(Some("D")), Vec::new());
    let targets = move_targets(&view, &LibraryItem::Folder(FolderId::new("A")));
    let expected = vec![
        (None, true),
        (Some("D"), false),
        (Some("A"), false),
        (Some("B"), false),
        (Some("C"), false),
        (Some("E"), true),
    ];
    assert_eq!(enabled_by_folder(&targets), expected);
    let depths: Vec<u8> = targets.iter().map(|target| target.depth).collect();
    assert_eq!(depths, vec![0, 1, 2, 3, 4, 1]);
}

#[test]
fn moving_a_map_disables_only_its_folder() {
    let view = ready_at(place("B"), tree(None), vec![map("m1", Some("B"))]);
    let targets = move_targets(&view, &LibraryItem::Map(MapId::new("m1")));
    let disabled: Vec<_> = enabled_by_folder(&targets)
        .into_iter()
        .filter(|(_, enabled)| !enabled)
        .collect();
    assert_eq!(disabled, vec![(Some("B"), false)]);
    assert_eq!(targets.len(), 6);
}

/// Uma corrente de 15 pastas (`L1` … `L15`) e, na raiz, `X` com a filha `Y`.
fn deep_chain() -> Vec<FolderSummary> {
    let names: Vec<String> = (1..=15).map(|level| format!("L{level}")).collect();
    let mut folders: Vec<FolderSummary> = names
        .iter()
        .enumerate()
        .map(|(at, name)| folder(name, at.checked_sub(1).map(|up| names[up].as_str())))
        .collect();
    folders.push(folder("X", None));
    folders.push(folder("Y", Some("X")));
    folders
}

#[test]
fn moving_a_folder_too_deep_is_disabled() {
    let view = ready_at(LibraryPlace::Folder(None), deep_chain(), Vec::new());
    let moving = move_targets(&view, &LibraryItem::Folder(FolderId::new("X")));
    let targets = enabled_by_folder(&moving);
    assert!(targets.contains(&(Some("L14"), true)));
    assert!(targets.contains(&(Some("L15"), false)));
}

#[test]
fn dropping_a_map_on_its_own_folder_is_refused() {
    let view = ready_at(place("A"), tree(None), vec![map("m1", Some("A"))]);
    let dragged = LibraryItem::Map(MapId::new("m1"));
    assert!(!can_drop(&view, &dragged, Some(&FolderId::new("A"))));
    assert!(can_drop(&view, &dragged, Some(&FolderId::new("E"))));
    assert!(can_drop(&view, &dragged, None));
    assert!(!can_drop(&view, &dragged, Some(&FolderId::new("sumiu"))));
}

#[test]
fn dropping_a_folder_into_its_descendant_is_refused() {
    let view = ready_at(LibraryPlace::Folder(None), tree(None), Vec::new());
    let dragged = LibraryItem::Folder(FolderId::new("A"));
    assert!(!can_drop(&view, &dragged, Some(&FolderId::new("C"))));
    assert!(can_drop(&view, &dragged, Some(&FolderId::new("D"))));
}

#[test]
fn current_folder_is_where_new_items_are_born() {
    let at_b = ready_at(place("B"), tree(None), Vec::new());
    assert_eq!(at_b.current_folder(), Some(FolderId::new("B")));
    let (searching, _) = at_b.search("x");
    assert_eq!(searching.current_folder(), None);
}
