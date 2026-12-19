//! A tela do editor: a grade da moldura (52 px | viewport | 272 px e
//! 48 px / 1fr / 32 px), o mapa em edição (documento, histórico e camada
//! ativa), a ferramenta ativa, os atalhos de teclado, a vista do viewport
//! (câmera, pan, zoom e navegação), o snap, o traço das formas com o estilo
//! da próxima forma, o autosave e, com `--stress-scene`, a cena de carga com o
//! medidor de fps.

mod autosave;
mod clipboard_events;
mod export_events;
mod grid_events;
mod group_events;
mod layer_events;
mod lighting_events;
mod note_events;
mod note_list;
mod open_map;
mod paint_events;
mod save_notice;
mod status_hint;
mod stress;
mod style_dock;
#[cfg(test)]
mod tests;
mod view_state;
mod viewport_pane;

use std::rc::Rc;

use daidalos_core::document::MapDocument;
use dioxus::prelude::*;

use self::autosave::{LeavePrompt, MapSaving, use_leave_guard, use_map_saving, use_opened_map};
use self::clipboard_events::{ClipboardTargets, use_clipboard};
use self::export_events::use_export_link;
use self::grid_events::use_grid_link;
use self::group_events::use_grouping;
use self::layer_events::{active_opacity_percent, layer_rows, use_layer_events};
use self::lighting_events::use_lighting_events;
use self::note_events::NoteLink;
use self::note_list::use_note_list;
use self::paint_events::{paint_bar, paint_hint_key, paint_key};
use self::save_notice::{SaveNotice, vertex_refusal_text};
#[cfg(test)]
use self::status_hint::blocked_hint;
use self::status_hint::status_hint;
use self::stress::{StressState, use_scene_mode};
use self::style_dock::{NextStyle, Selected, next_opening_key, style_bar, use_selection_style};
use self::view_state::{MapLook, ViewState};
use self::viewport_pane::{
    AreaToolState, DrawingState, LightToolState, ObjectToolState, PaintGestureState,
    ScatterToolState, SelectionState, ViewportPane, use_cancel_gestures_on_change,
    use_drawn_commit,
};
use crate::components::ExportStrip;
use crate::editor::ObjectImports;
use crate::editor::frame::ObjectsPanelEvent;
use crate::editor::frame::{
    ShapeStyle, SidePanels, StatusBar, TitleBar, TitleBarHistory, TitleCrumb, ToolBar, WallStyle,
};
use crate::editor::history_keys::{HistoryAction, history_action};
use crate::editor::map_editing::{LayerKind, MapEditing};
use crate::editor::navigation_keys::navigation_action;
use crate::editor::opening_placing::OpeningChoice;
use crate::editor::pan_gesture::is_pan_key;
use crate::editor::selection_gesture::selection_key;
use crate::editor::tool::EditorTool;
use crate::i18n::use_translator;
use crate::state::SaveStatus;

pub use self::autosave::MapSaveLink;
pub use self::open_map::EditorRoute;

/// Desfaz ou refaz um passo; a recusa do core fica no log (o documento não
/// muda).
fn step_history(mut editing: Signal<Option<MapEditing>>, action: HistoryAction) {
    let mut guard = editing.write();
    let Some(state) = guard.as_mut() else { return };
    let stepped = match action {
        HistoryAction::Undo => state.undo(),
        HistoryAction::Redo => state.redo(),
    };
    if let Err(error) = stepped {
        tracing::warn!(%error, ?action, "history step refused");
    }
}

/// Desfazer e refazer da barra de título; sem mapa em edição, nenhum.
fn use_title_bar_history(editing: Signal<Option<MapEditing>>) -> Option<TitleBarHistory> {
    let on_undo = use_callback(move |()| step_history(editing, HistoryAction::Undo));
    let on_redo = use_callback(move |()| step_history(editing, HistoryAction::Redo));
    let guard = editing.read();
    let state = guard.as_ref()?;
    Some(TitleBarHistory {
        can_undo: state.can_undo(),
        can_redo: state.can_redo(),
        on_undo,
        on_redo,
    })
}

/// As ferramentas de camada que a barra desabilita: todas com o salvamento
/// parado; senão, as que a camada ativa recusa (travada, oculta, ausente ou de
/// outro tipo). Sem mapa em edição, nenhuma.
fn unavailable_tools(editing: Signal<Option<MapEditing>>, stopped: bool) -> Vec<EditorTool> {
    let guard = editing.read();
    EditorTool::ALL
        .into_iter()
        .filter(|tool| LayerKind::needed_by(*tool).is_some())
        .filter(|tool| {
            stopped
                || guard
                    .as_ref()
                    .is_some_and(|state| state.active_layer_block_for(*tool).is_some())
        })
        .collect()
}

/// A moldura do editor. Com `document`, o viewport desenha o fundo, as
/// camadas visíveis e o grid dele; o documento
/// vira um [`MapEditing`] (refeito quando o `document` recebido muda), que
/// Ctrl+Z, Ctrl+Y, Ctrl+Shift+Z e os botões da barra de título desfazem e
/// refazem. O painel Camadas cria, apaga, renomeia, reordena, oculta, trava e
/// ajusta a opacidade por comando (id novo pela `IdSource` do contexto) e
/// troca a camada ativa. Retângulo e Elipse traçam por arraste (Shift =
/// quadrado/círculo), o Polígono clique a clique (fecha no primeiro ponto, no
/// duplo clique ou no Enter; Backspace tira o último ponto; Esc desiste), com
/// o snap do rodapé invertido pelo Alt e a prévia no viewport; a forma entra
/// na camada ativa por comando, com o estilo da barra de estilo (no topo
/// do viewport enquanto uma forma está escolhida) e id
/// da `IdSource`. A Parede traça ponto a ponto numa camada de Paredes (duplo
/// clique ou Enter termina, o primeiro ponto fecha), com o estilo da barra
/// "Próxima parede". A Porta/Janela põe o vão arrastando sobre a parede.
/// Camada ativa travada, oculta ou ausente desabilita as
/// formas e troca a dica do rodapé pelo motivo. O Pincel (B), a Célula (C) e a
/// Borracha (E), numa camada de Chão, mostram a barra deles (os valores ficam
/// só em memória); o arraste pinta ou apaga num passo de undo, `[` e `]`
/// mudam o tamanho e Esc ou Ctrl+Z no meio desistem. A Selecionar pega formas da
/// camada ativa (clique, Shift soma/tira, caixa), move, redimensiona pelas 8
/// alças, Del apaga e Esc limpa, cada gesto um passo de undo, e a barra de
/// estilo da seleção repinta as selecionadas. Numa camada de Paredes ela pega
/// paredes e aberturas, move as paredes e troca o estilo delas. Numa camada de
/// Objetos ela move, escala pelos cantos, gira pela alça redonda, espelha (X,
/// Y), duplica (Ctrl+D) e apaga, com a barra da seleção. Numa camada de
/// Iluminação ela pega luzes (pelo marcador) e áreas, move as duas juntas,
/// redimensiona as áreas, duplica, apaga e muda os valores na barra. O Objeto,
/// numa camada de Objetos, mostra o painel Objetos e a barra "Próximo objeto":
/// o escolhido segue o cursor e o clique o coloca (Shift+roda gira, Alt+roda
/// escala, X e Y espelham). A Dispersão (S) usa o mesmo painel, marcando
/// vários, com a barra do pincel: o arraste mostra a prévia e soltar cria todos
/// num passo de undo (Esc ou sair do viewport desiste). A Luz (I), numa camada
/// de Iluminação, mostra a barra "Próxima luz" e o alcance sob o cursor, e o
/// clique põe o ponto de luz. A Área de luz (A), na mesma camada, mostra a
/// barra "Próxima área" (forma e efeito) e traça como as formas. Com `save` (a rota), o mapa se salva
/// sozinho 2 s depois da última mudança: o estado na barra de título, o aviso
/// no topo do viewport nas falhas, a edição travada no conflito e a saída pelo
/// caminho ou pelo Sair segurada pelo "Sair sem salvar?" quando não salvou.
/// `path` vai para a barra de título;
/// `overlay` toma o lugar do mapa no viewport (abrindo, não encontrado,
/// erro). Sem nada disso, a moldura sem documento da cena de carga. Clique
/// escolhe a ferramenta; a tecla do atalho também, e deixa o tooltip dela
/// aberto até o próximo clique ou tecla. O viewport arrasta com o botão do
/// meio, o direito, espaço + esquerdo ou o esquerdo com a Mão, e aproxima na
/// roda, mantendo o ponto sob o cursor. As setas, Ctrl+=/Ctrl+−, Shift+1
/// (enquadrar tudo) e Shift+0 (ir para a origem) e os botões do rodapé
/// navegam; o snap nasce ligado e o rodapé o troca. Com
/// [`SceneMode::Stress`](crate::launch_options::SceneMode::Stress) no contexto
/// (a flag `--stress-scene`), desenha a cena de carga a 25 % e mostra o fps
/// no rodapé. O botão "grid" do rodapé muda cor, opacidade, espessura, traço e
/// visibilidade do grid por comando (o arraste só mostra a prévia), e `#` o
/// mostra ou oculta. Ctrl+C, X, V e D copiam, recortam, colam no cursor (ou no
/// centro da vista) e duplicam a seleção, e Ctrl+G
/// e Ctrl+Shift+G agrupam e desagrupam. "Exportar" e Ctrl+E abrem o diálogo de exportar o mapa; a faixa
/// da exportação fica acima do rodapé.
///
/// # Examples
///
/// ```
/// use daidalos_app::i18n::Translator;
/// use daidalos_app::routes::EditorScreen;
/// use dioxus::prelude::*;
///
/// let mut dom = VirtualDom::new(|| rsx! { EditorScreen {} });
/// dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
/// dom.rebuild_in_place();
/// assert!(dioxus_ssr::render(&dom).contains("class=\"editor-frame\""));
/// ```
#[component]
pub fn EditorScreen(
    #[props(default)] path: Vec<TitleCrumb>,
    #[props(default)] document: Option<MapDocument>,
    #[props(default)] overlay: Option<Element>,
    #[props(default)] save: Option<MapSaveLink>,
) -> Element {
    let doc_version = save.as_ref().map(|link| link.doc_version);
    let (editing, autosave) = use_opened_map(document.as_ref(), doc_version);
    let saving = use_map_saving(editing, autosave, save);
    rsx! { EditorFrame { path, editing, overlay, saving } }
}

/// A moldura sobre o mapa em edição `editing` (os testes montam o histórico
/// antes de abrir) e, com `saving`, o salvamento dele.
#[component]
fn EditorFrame(
    path: Vec<TitleCrumb>,
    editing: Signal<Option<MapEditing>>,
    overlay: Option<Element>,
    #[props(default)] saving: Option<MapSaving>,
) -> Element {
    let translator = use_translator();
    let map = use_memo(move || {
        let guard = editing.read();
        guard
            .as_ref()
            .map(|state| Rc::new(state.document().clone()))
    })();
    let mut look = MapLook::of(map.as_deref());
    let content = map.as_deref().and_then(MapDocument::content_bounds);
    let mut active = use_signal(EditorTool::default);
    let block = editing
        .read()
        .as_ref()
        .and_then(|state| state.active_layer_block_for(active()));
    let save = saving.as_ref().map(MapSaving::status);
    let stopped = matches!(save, Some(SaveStatus::Stopped(_)));
    let editable = block.is_none() && !stopped;
    let unavailable = unavailable_tools(editing, stopped);
    let history = use_title_bar_history(editing).filter(|_| !stopped);
    let on_layer_event = use_layer_events(editing).filter(|_| !stopped);
    let layers = map.as_deref().map_or_else(Vec::new, layer_rows);
    let on_lighting = use_lighting_events(editing).filter(|_| !stopped);
    let lighting = map.as_deref().map(MapDocument::lighting);
    let (active_layer, layer_opacity) = editing.read().as_ref().map_or((None, None), |state| {
        (state.active_layer(), active_opacity_percent(state))
    });
    let mut tip_shown = use_signal(|| false);
    let mut snap_on = use_signal(|| true);
    let next_shape = use_signal(ShapeStyle::default);
    let next_wall = use_signal(WallStyle::default);
    let next_opening = use_signal(OpeningChoice::default);
    let note_link = NoteLink::use_provide(editing);
    let drawing = DrawingState::use_new();
    let area = AreaToolState::use_new(editing, drawing);
    let selecting = SelectionState::use_new(editing);
    let scatter = ScatterToolState::use_new(editing);
    let painting = PaintGestureState::use_new(editing);
    use_cancel_gestures_on_change((drawing, selecting, scatter, painting), active, editing);
    let selects = map.is_some() && editable && active() == EditorTool::Select;
    let notes = map.is_some() && editable && active() == EditorTool::Note;
    let objects = ObjectToolState::use_new(editing);
    let places = map.is_some() && editable && active() == EditorTool::ObjectTool;
    let scatters = map.is_some() && editable && active() == EditorTool::Scatter;
    let lamp = LightToolState::use_new(editing);
    let lights = map.is_some() && editable && active() == EditorTool::Light;
    let draws_areas = map.is_some() && editable && active() == EditorTool::AreaLight;
    let object_panel = map
        .as_deref()
        .filter(|_| places || scatters)
        .map(|document| {
            let mut panel = objects.panel_state(document);
            if scatters {
                panel.chosen = scatter.chosen();
            }
            panel
        });
    let ObjectImports(mut imports) = use_context_provider(|| ObjectImports(Signal::new(0)));
    let on_object_event = use_callback(move |event| match event {
        ObjectsPanelEvent::Imported => imports += 1,
        ObjectsPanelEvent::Pick(choice) if *active.peek() == EditorTool::Scatter => {
            scatter.toggle(choice);
        }
        ObjectsPanelEvent::Pick(choice) => objects.pick(choice),
    });
    let selected = editing
        .read()
        .as_ref()
        .and_then(Selected::of)
        .filter(|_| !stopped);
    let grouping = use_grouping(editing, editable);
    let group = grouping.controls();
    let selection_hint = selected.as_ref().map(|shown| shown.hint_key(group.whole));
    let hint = status_hint(&translator, stopped, block.as_ref(), selection_hint).or_else(|| {
        let opens = active() == EditorTool::OpeningTool;
        opens.then(|| drawing.opening_hint(&translator, next_opening().kind()))
    });
    let hint = hint.or_else(|| {
        let empty = scatters && scatter.nothing_chosen();
        empty.then(|| translator.tr("editor-scatter-empty-hint"))
    });
    let hint = hint.or_else(|| area.hint(&translator).filter(|_| draws_areas));
    let paints = active().paint_tool().filter(|_| map.is_some() && editable);
    let hint = hint.or_else(|| paint_hint_key(painting, active()).map(|key| translator.tr(key)));
    let refusal = selecting
        .refusal(editing)
        .filter(|_| selects)
        .map(|refusal| vertex_refusal_text(&translator, refusal));
    let warn = refusal.is_some();
    let hint = refusal.or(hint);
    let on_selection_style = use_selection_style(editing);
    let commit = use_drawn_commit(editing, next_shape, next_wall, next_opening);
    let commit = area.use_commit(active, commit);
    let on_drawn = (map.is_some() && editable).then_some(commit);
    let next = on_drawn.and_then(|_| NextStyle::of(active(), next_shape, next_wall, next_opening));
    let selected = selected.map(|shown| (shown, group));
    let style_bar = style_bar(&translator, selected, on_selection_style, next)
        .or_else(|| places.then(|| objects.bar(&translator)))
        .or_else(|| scatters.then(|| scatter.bar()))
        .or_else(|| lights.then(|| lamp.bar(&translator)))
        .or_else(|| draws_areas.then(|| area.bar(&translator)))
        .or_else(|| paints.map(|tool| paint_bar(painting, tool)));
    let mode = use_scene_mode();
    let view = ViewState::use_new(mode);
    let clipboard = use_clipboard(&ClipboardTargets {
        editing,
        view,
        snap_on,
        active,
        note_link,
    });
    let not_pasted = clipboard.refusal_text(&translator);
    let warn = warn || not_pasted.is_some();
    let hint = not_pasted.or(hint);
    let note_list = use_note_list(editing, active, view, stopped);
    let stress = StressState::use_new(mode);
    let leave = use_leave_guard(saving.clone());
    let export = use_export_link(editing, stopped);
    let grid = use_grid_link(editing, stopped);
    look.grid = grid.shown(look.grid);
    let grid_control = grid.control(map.as_deref().map(MapDocument::grid));
    let path = leave.guard_path(path);
    let map_name = map
        .as_deref()
        .map_or_else(String::new, |map| map.name().as_str().to_owned());
    let notice = saving.map(|saving| {
        let status = saving.status();
        rsx! { SaveNotice { status, on_action: move |action| saving.act(action) } }
    });
    rsx! {
        div {
            class: "editor-frame",
            // Sem foco nada recebe o keydown: a moldura pega o foco ao montar e
            // em qualquer clique dentro dela (tabindex -1 fica fora do Tab).
            tabindex: "-1",
            onmounted: move |event| note_link.frame_mounted(&event),
            onmousedown: move |_| clipboard.dismiss(),
            onkeydown: move |event| {
                if export.takes_key(&event) || grid.takes_key(&event) {
                    tip_shown.set(false);
                    return;
                }
                if let Some(action) = navigation_action(&event.key(), event.code(), event.modifiers()) {
                    // As setas rolariam a página e Ctrl+=/− dariam zoom no WebView2.
                    event.prevent_default();
                    tip_shown.set(false);
                    view.navigate(action, content);
                    return;
                }
                if paint_key(painting, paints, &event.key(), event.modifiers()) {
                    // Ctrl+Z no meio do traço só desiste dele.
                    event.prevent_default();
                    tip_shown.set(false);
                    return;
                }
                if let Some(action) = history_action(&event.key(), event.modifiers()) {
                    event.prevent_default();
                    tip_shown.set(false);
                    step_history(editing, action);
                    return;
                }
                if event.key() == Key::Escape && scatter.cancel() {
                    return;
                }
                if clipboard.takes_key(&event, stopped) || grouping.takes_key(&event) {
                    tip_shown.set(false);
                    return;
                }
                if let Some(key) = selection_key(&event.key())
                    && selecting.key(editing, key, editable)
                {
                    // Backspace não pode voltar a página.
                    event.prevent_default();
                    return;
                }
                if selects && on_selection_style.selection_key(&event.key(), event.modifiers()) {
                    // Ctrl+D abriria os favoritos do WebView2.
                    event.prevent_default();
                    return;
                }
                if places && objects.key(&event.key(), event.modifiers()) {
                    tip_shown.set(false);
                    return;
                }
                let opens = editable && active() == EditorTool::OpeningTool;
                let next = opens.then_some(next_opening);
                if next_opening_key(next, &event.key(), event.modifiers()) {
                    tip_shown.set(false);
                    return;
                }
                if let Some(used) = drawing.key(&event.key()) {
                    // Enter não pode apertar o botão em foco; Backspace não volta.
                    event.prevent_default();
                    if let Some(drawn) = used.drawn {
                        commit.call(drawn);
                    }
                    return;
                }
                if is_pan_key(&event.key()) {
                    // O espaço não pode apertar o botão de ferramenta em foco.
                    event.prevent_default();
                    let mut pan = view.pan;
                    pan.write().press_space();
                    return;
                }
                let picked = EditorTool::from_key_press(&event.key(), event.modifiers());
                // Outra tecla (Tab, Esc) fecha o tooltip aberto pelo atalho.
                tip_shown.set(picked.is_some());
                if let Some(tool) = picked {
                    active.set(tool);
                }
            },
            onkeyup: move |event| {
                if is_pan_key(&event.key()) {
                    let mut pan = view.pan;
                    pan.write().release_space();
                }
            },
            TitleBar { path, history, save, export: export.button() }
            ToolBar {
                active: active(),
                show_tip: tip_shown(),
                unavailable,
                on_select: move |tool| {
                    active.set(tool);
                    tip_shown.set(false);
                },
            }
            ViewportPane {
                view,
                scene: stress.scene.clone(),
                document: drawing.previewed(map, editing, next_opening()),
                look,
                overlay,
                notice,
                style_bar,
                tool: area.stroke_tool(active()),
                drawing,
                snap_on: snap_on(),
                on_drawn,
                editing,
                selecting,
                selects,
                notes,
                objects,
                places,
                scatter,
                scatters,
                lamp,
                lights,
                painting,
                paints,
                sized_area: draws_areas.then_some(area),
            }
            SidePanels {
                layers,
                active_layer,
                layer_opacity,
                on_layer_event,
                lighting,
                on_lighting,
                notes: note_list.rows,
                on_note_event: note_list.on_event,
                objects: object_panel,
                on_object_event,
            }
            ExportStrip {}
            StatusBar {
                tool: active(),
                cursor: (view.cursor)(),
                zoom_percent: (view.camera)().zoom_percent(),
                frame_rate: stress.readout(),
                snap_on: snap_on(),
                grid_control,
                on_navigate: move |action| view.navigate(action, content),
                on_toggle_snap: move |()| snap_on.toggle(),
                hint,
                warn,
            }
            LeavePrompt { guard: leave, map_name }
            {export.dialog()}
        }
    }
}
