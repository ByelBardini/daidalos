use std::cell::RefCell;
use std::rc::Rc;

use daidalos_core::commands::EditCommand;
use daidalos_core::document::{ExportArea, LayerId, LightingSettings};
use daidalos_core::export::{AreaChoice, ImageFormat};
use daidalos_core::geometry::{CellCoord, PixelsPerCell};

use super::*;
use crate::editor::export_options::FormatChoice;
use crate::editor::export_options::fixtures::{add_notes, check_box, hide_grid, room_map, run};
use crate::i18n::Translator;
use crate::i18n::recording::RecordingSubscriber;
use crate::routes::library::fixtures::dom_events::{Listeners, mount, mouse, rerender, type_text};

mod lorkarium;

#[derive(Clone, Default)]
struct EventLog(Rc<RefCell<Vec<ExportDialogEvent>>>);

impl PartialEq for EventLog {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

#[component]
fn Logged(log: EventLog, map: MapDocument, memory: ExportMemory, busy: bool) -> Element {
    let sink = log.0.clone();
    rsx! {
        ExportDialog { map, memory, busy, on_event: move |event| sink.borrow_mut().push(event) }
    }
}

fn dialog(map: MapDocument, memory: ExportMemory, busy: bool) -> (VirtualDom, EventLog) {
    let log = EventLog::default();
    let props = LoggedProps {
        log: log.clone(),
        map,
        memory,
        busy,
    };
    let dom = VirtualDom::new_with_props(Logged, props);
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    (dom, log)
}

/// O HTML do diálogo; falha se alguma chave do Fluent faltou.
fn render_with(map: MapDocument, memory: ExportMemory, busy: bool) -> String {
    let (html, events) = RecordingSubscriber::capture(|| {
        let (mut dom, _) = dialog(map, memory, busy);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    });
    let warnings: Vec<&String> = events
        .iter()
        .filter(|line| line.starts_with("WARN") || line.starts_with("ERROR"))
        .collect();
    assert!(warnings.is_empty(), "{warnings:?}");
    html
}

fn render(map: MapDocument) -> String {
    render_with(map, ExportMemory::default(), false)
}

fn memory(format: FormatChoice, pixels: f32) -> ExportMemory {
    ExportMemory {
        format,
        pixels_per_cell: PixelsPerCell::clamped(pixels),
        ..ExportMemory::default()
    }
}

/// A tag do botão cujo texto é `label`.
fn button<'html>(html: &'html str, label: &str) -> &'html str {
    let end = html.find(&format!(">{label}</button>"));
    assert!(end.is_some(), "no button {label}: {html}");
    let end = end.unwrap_or_default();
    let start = html[..end].rfind("<button").expect("the tag opens");
    &html[start..end]
}

fn disabled(html: &str, label: &str) -> bool {
    button(html, label).contains(" disabled")
}

#[test]
fn the_default_shows_the_size_and_allows_exporting() {
    let html = render(room_map(10, 6));
    assert!(html.contains("12 × 8 células · 840 × 560 px"), "{html}");
    assert!(button(&html, "PNG").contains("aria-checked=\"true\""));
    assert!(button(&html, "70").contains("aria-checked=\"true\""));
    assert!(!disabled(&html, "Exportar…"), "{html}");
    for absent in [
        "Qualidade",
        "Sem perdas",
        "export__error",
        "export__warning",
    ] {
        assert!(!html.contains(absent), "{absent}: {html}");
    }
}

#[test]
fn layers_are_listed_from_the_top_one() {
    let html = render(room_map(10, 6));
    let positions: Vec<usize> = ["Iluminação", "Objetos", "Paredes", "Chão"]
        .iter()
        .map(|name| html.find(&format!(">{name}</label>")).expect(name))
        .collect();
    assert!(positions.is_sorted(), "{positions:?}: {html}");
}

#[test]
fn the_notes_layer_has_no_checkbox() {
    let map = room_map(10, 6);
    let notes = map.layer(LayerId::FIFTH).expect("the notes layer");
    assert!(notes.visible());
    let html = render(map);
    assert!(!html.contains(">Notas</label>"), "{html}");
    assert!(html.contains(">Chão</label>"), "{html}");
}

#[test]
fn a_large_image_warns_and_still_exports() {
    let html = render_with(room_map(94, 88), memory(FormatChoice::Png, 200.0), false);
    assert!(
        html.contains("96 × 90 células · 19.200 × 18.000 px"),
        "{html}"
    );
    assert!(
        html.contains(
            "A imagem terá 19.200 px de lado e vai usar cerca de 1,3 GB de memória. \
             Reduza os pixels por célula ou exporte só a área marcada."
        ),
        "{html}"
    );
    assert!(!disabled(&html, "Exportar…"), "{html}");
}

#[test]
fn a_thin_large_image_never_reports_zero_memory() {
    let html = render_with(room_map(98, 1), memory(FormatChoice::Png, 200.0), false);
    assert!(html.contains("cerca de 0,1 GB"), "{html}");
}

#[test]
fn over_the_webp_limit_shows_the_error_and_blocks() {
    let html = render_with(room_map(94, 88), memory(FormatChoice::Webp, 200.0), false);
    assert!(
        html.contains(
            "O WebP vai até 16.383 px de lado. Use PNG ou JPG, ou reduza os pixels por célula."
        ),
        "{html}"
    );
    assert!(disabled(&html, "Exportar…"), "{html}");
}

#[test]
fn over_the_jpg_limit_does_not_suggest_jpg() {
    let html = render_with(room_map(400, 6), memory(FormatChoice::Jpeg, 200.0), false);
    assert!(
        html.contains("O JPG vai até 65.535 px de lado. Use PNG, ou reduza"),
        "{html}"
    );
    assert!(disabled(&html, "Exportar…"), "{html}");
}

#[test]
fn an_empty_map_says_so_without_a_size_and_blocks() {
    let mut map = room_map(10, 6);
    let hide = EditCommand::SetLayerVisible {
        id: LayerId::FIRST,
        visible: false,
    };
    run(&mut map, hide);
    let html = render(map);
    assert!(
        html.contains("Não há nada para exportar. Escolha uma camada com desenho."),
        "{html}"
    );
    assert!(!html.contains("export__size"), "{html}");
    assert!(disabled(&html, "Exportar…"), "{html}");
}

#[test]
fn a_drawing_beyond_the_image_limit_cites_its_cells() {
    let html = render(room_map(1_200, 6));
    assert!(html.contains("O desenho ocupa 1.202 × 8 células"), "{html}");
    assert!(disabled(&html, "Exportar…"), "{html}");
}

#[test]
fn quality_shows_only_where_it_loses() {
    let map = || room_map(10, 6);
    let jpg = render_with(map(), memory(FormatChoice::Jpeg, 70.0), false);
    assert!(jpg.contains("Qualidade") && !jpg.contains("Sem perdas"));
    assert!(jpg.contains("--slider-fill: 90%"), "{jpg}");
    let webp = render_with(map(), memory(FormatChoice::Webp, 70.0), false);
    assert!(webp.contains("Qualidade") && webp.contains("Sem perdas"));
    let lossless = ExportMemory {
        lossless: true,
        ..memory(FormatChoice::Webp, 70.0)
    };
    let html = render_with(map(), lossless, false);
    assert!(
        html.contains("Sem perdas") && !html.contains("Qualidade"),
        "{html}"
    );
}

#[test]
fn the_lighting_box_exists_only_with_the_map_lighting_on() {
    let map = room_map(10, 6);
    assert!(!map.lighting().enabled);
    assert!(!render(map.clone()).contains("Escuridão e luzes"));
    let mut lit = map;
    let settings = LightingSettings {
        enabled: true,
        ..LightingSettings::default()
    };
    run(&mut lit, EditCommand::SetLighting { settings });
    assert!(render(lit).contains("Escuridão e luzes"));
}

#[test]
fn without_a_marked_area_it_offers_to_mark_one() {
    let html = render(room_map(10, 6));
    assert!(disabled(&html, "Área marcada"), "{html}");
    assert!(html.contains("Marcar área"), "{html}");
    assert!(!html.contains("Remover área"), "{html}");
}

#[test]
fn a_marked_area_is_chosen_and_can_be_adjusted_or_removed() {
    let mut map = room_map(10, 6);
    let area = ExportArea::new(CellCoord::new(0, 0), 11, 8).expect("a valid area");
    run(&mut map, EditCommand::SetExportArea { area: Some(area) });
    let html = render(map);
    assert!(button(&html, "Área marcada").contains("aria-checked=\"true\""));
    assert!(!disabled(&html, "Área marcada"), "{html}");
    assert!(html.contains("11 × 8 células · 770 × 560 px"), "{html}");
    assert!(html.contains("Ajustar área") && html.contains("Remover área"));
    assert!(!html.contains("Marcar área"), "{html}");
}

#[test]
fn a_running_export_blocks_another_and_says_why() {
    let html = render_with(room_map(10, 6), ExportMemory::default(), true);
    assert!(
        html.contains("Já há uma exportação em andamento."),
        "{html}"
    );
    assert!(disabled(&html, "Exportar…"), "{html}");
}

/// Clica em cada elemento que ouve clique, um DOM novo por vez, e devolve o
/// que o diálogo pediu.
fn every_click(map: &MapDocument) -> Vec<ExportDialogEvent> {
    let count = mount(&mut dialog(map.clone(), ExportMemory::default(), false).0)
        .of("click")
        .len();
    (0..count)
        .flat_map(|index| {
            let (mut dom, log) = dialog(map.clone(), ExportMemory::default(), false);
            let target = mount(&mut dom).of("click")[index];
            mouse(&dom, "click", target);
            log.0.take()
        })
        .collect()
}

#[test]
fn the_buttons_ask_for_what_they_say() {
    let mut map = room_map(10, 6);
    let area = ExportArea::new(CellCoord::new(0, 0), 4, 3).expect("a valid area");
    run(&mut map, EditCommand::SetExportArea { area: Some(area) });
    let events = every_click(&map);
    for expected in [
        ExportDialogEvent::MarkArea,
        ExportDialogEvent::ClearArea,
        ExportDialogEvent::Close,
    ] {
        assert!(events.contains(&expected), "{expected:?}: {events:?}");
    }
    let exported = events.iter().find_map(|event| match event {
        ExportDialogEvent::Export(options) => Some(options),
        _ => None,
    });
    let options = exported.expect("Exportar… asks for the export");
    assert_eq!(options.format, ImageFormat::Png);
    assert_eq!(options.area, AreaChoice::Marked);
    assert_eq!(events.len(), 4, "{events:?}");
}

fn click(dom: &mut VirtualDom, listeners: &Listeners, label: &str) -> Listeners {
    mouse(dom, "click", listeners.with_attr("aria-label", label));
    rerender(dom)
}

#[test]
fn choices_change_the_size_and_a_bad_typed_value_is_refused_in_the_field() {
    let (mut dom, _) = dialog(room_map(10, 6), ExportMemory::default(), false);
    let listeners = mount(&mut dom);
    let other = listeners.with_attr("aria-label", "Outro valor de pixels por célula");
    click(&mut dom, &listeners, "140");
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("1.680 × 1.120 px"), "{html}");
    type_text(&dom, other, "9");
    rerender(&mut dom);
    let html = dioxus_ssr::render(&dom);
    assert!(
        html.contains("Pixels por célula vai de 10 a 400."),
        "{html}"
    );
    assert!(!html.contains("export__size"), "{html}");
    assert!(disabled(&html, "Exportar…"), "{html}");
}

#[test]
fn a_locked_map_disables_the_area_actions() {
    fn locked() -> Element {
        rsx! { ExportDialog { map: room_map(10, 6), locked: true, on_event: |_| {} } }
    }
    let mut dom = VirtualDom::new(locked);
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    dom.rebuild_in_place();
    let html = dioxus_ssr::render(&dom);
    let actions = "class=\"export__row export__area-actions\" disabled";
    assert!(html.contains(actions), "{html}");
    let free = render(room_map(10, 6));
    assert!(!free.contains("export__area-actions\" disabled"), "{free}");
}

#[test]
fn a_visible_notes_layer_does_not_enter_the_chosen_layers() {
    let form = ExportForm::new(&room_map(10, 6), ExportMemory::default());
    assert!(form.includes(LayerId::FIRST));
    assert!(!form.includes(LayerId::FIFTH));
}

const MASTER: &str = "Imagem do mestre";
const KEEP_AWAY: &str = "Não mande este arquivo para os jogadores.";

fn noted_map(texts: &[&str]) -> MapDocument {
    let mut map = room_map(10, 6);
    add_notes(&mut map, texts);
    map
}

/// O diálogo montado com "Imagem do mestre" marcada. A ordem dos ouvintes não é
/// a do DOM, então marca todas as caixas: as outras já estão como o teste quer.
fn master_checked(map: MapDocument, memory: ExportMemory) -> (VirtualDom, EventLog, Listeners) {
    let (mut dom, log) = dialog(map, memory, false);
    let listeners = mount(&mut dom);
    for target in listeners.of("change") {
        check_box(&dom, target);
    }
    let listeners = rerender(&mut dom).and(listeners);
    (dom, log, listeners)
}

fn exported_layers(dom: &VirtualDom, log: &EventLog, listeners: &Listeners) -> Vec<LayerId> {
    let confirm = listeners.with_attr("class", "primary-button primary-button--inline");
    mouse(dom, "click", confirm);
    let events = log.0.take();
    let exported = events.iter().find_map(|event| match event {
        ExportDialogEvent::Export(options) => Some(options.layers.clone()),
        _ => None,
    });
    exported.expect("Exportar… asks for the export")
}

#[test]
fn the_master_box_starts_unchecked_and_the_players_image_has_no_notes_layer() {
    let map = noted_map(&["Armadilha"]);
    let html = render(map.clone());
    assert!(html.contains(MASTER), "{html}");
    assert!(!html.contains(KEEP_AWAY), "{html}");
    let (mut dom, log) = dialog(map, ExportMemory::default(), false);
    let listeners = mount(&mut dom);
    assert!(!exported_layers(&dom, &log, &listeners).contains(&LayerId::FIFTH));
}

#[test]
fn checking_it_warns_with_the_count_and_sizes_the_legend() {
    let map = noted_map(&["Armadilha", "Tesouro"]);
    let (dom, log, listeners) = master_checked(map.clone(), ExportMemory::default());
    let html = dioxus_ssr::render(&dom);
    assert!(
        html.contains(
            "Sai com os pinos numerados e o texto das 2 notas numa legenda. \
             Não mande este arquivo para os jogadores."
        ),
        "{html}"
    );
    assert!(html.contains("px, com a legenda"), "{html}");
    assert!(!html.contains("840 × 560"), "{html}");
    let layers = exported_layers(&dom, &log, &listeners);
    assert!(layers.contains(&LayerId::FIFTH), "{layers:?}");
}

#[test]
fn one_note_is_told_in_the_singular() {
    let (dom, ..) = master_checked(noted_map(&["Chave"]), ExportMemory::default());
    let html = dioxus_ssr::render(&dom);
    assert!(
        html.contains("Sai com o pino numerado e o texto da nota numa legenda."),
        "{html}"
    );
}

#[test]
fn without_a_visible_note_there_is_no_box() {
    assert!(!render(room_map(10, 6)).contains(MASTER));
    let mut hidden = noted_map(&["Armadilha"]);
    let id = LayerId::FIFTH;
    run(
        &mut hidden,
        EditCommand::SetLayerVisible { id, visible: false },
    );
    assert!(!render(hidden).contains(MASTER));
}

#[test]
fn the_legend_over_the_webp_limit_blocks_the_export() {
    // 82 células a 200 px são 16.400; o mapa cabe no WebP, a legenda não.
    let map_side = room_map(79, 6);
    let webp = memory(FormatChoice::Webp, 200.0);
    assert!(!disabled(
        &render_with(map_side.clone(), webp, false),
        "Exportar…"
    ));
    let mut wide = map_side;
    add_notes(&mut wide, &["Armadilha"]);
    let (dom, ..) = master_checked(wide, webp);
    let html = dioxus_ssr::render(&dom);
    assert!(html.contains("O WebP vai até 16.383 px de lado."), "{html}");
    assert!(disabled(&html, "Exportar…"), "{html}");
}

/// Se a caixa "Grid" sai marcada no HTML.
fn grid_box_checked(map: MapDocument) -> bool {
    let html = render(map);
    let end = html.find(">Grid</label>").expect("the grid box");
    let start = html[..end].rfind("<input").expect("the input opens");
    html[start..end].contains(" checked=true")
}

#[test]
fn the_grid_box_opens_as_the_map_grid() {
    let map = room_map(10, 6);
    assert!(grid_box_checked(map.clone()));
    assert!(!grid_box_checked(hide_grid(&map)));
}
#[test]
fn checking_the_grid_box_over_a_hidden_grid_exports_the_grid() {
    let map = hide_grid(&room_map(10, 6));
    let (mut dom, log) = dialog(map, ExportMemory::default(), false);
    let listeners = mount(&mut dom);
    for target in listeners.of("change") {
        check_box(&dom, target);
    }
    let listeners = rerender(&mut dom).and(listeners);
    let confirm = listeners.with_attr("class", "primary-button primary-button--inline");
    mouse(&dom, "click", confirm);
    let events = log.0.take();
    let grid = events.iter().find_map(|event| match event {
        ExportDialogEvent::Export(options) => Some(options.grid),
        _ => None,
    });
    assert_eq!(grid, Some(true), "{events:?}");
}
