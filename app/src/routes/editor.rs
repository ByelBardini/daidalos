//! A tela do editor: a grade da moldura (52 px | viewport | 272 px e
//! 48 px / 1fr / 32 px), o mapa em edição (documento, histórico e camada
//! ativa), a ferramenta ativa, os atalhos de teclado, a vista do viewport
//! (câmera, pan, zoom e navegação), o snap, o traço das formas com o estilo
//! da próxima forma, o autosave e, com `--stress-scene`, a cena de carga com o
//! medidor de fps.

mod autosave;
mod open_map;
mod save_notice;
mod stress;
#[cfg(test)]
mod tests;
mod view_state;
mod viewport_pane;

use std::rc::Rc;
use std::sync::Arc;

use daidalos_core::commands::{CommandError, EditCommand};
use daidalos_core::document::{Layer, LayerName, MapDocument};
use dioxus::prelude::*;

use self::autosave::{LeavePrompt, MapSaving, use_leave_guard, use_map_saving, use_opened_map};
use self::save_notice::SaveNotice;
use self::stress::{StressState, use_scene_mode};
use self::view_state::{MapLook, ViewState};
use self::viewport_pane::{
    DrawingState, SelectionState, ViewportPane, apply_selection_key, use_cancel_gestures_on_change,
    use_shape_commit,
};
use crate::editor::frame::{
    LayerRow, LayersPanelEvent, SelectedShapes, ShapeStyle, SidePanels, StatusBar, StyleEdit,
    TitleBar, TitleBarAccount, TitleBarHistory, TitleCrumb, ToolBar, next_layer_name,
};
use crate::editor::history_keys::{HistoryAction, history_action};
use crate::editor::map_editing::{LayerBlock, MapEditing};
use crate::editor::navigation_keys::navigation_action;
use crate::editor::pan_gesture::is_pan_key;
use crate::editor::polygon_drawing::PolygonStep;
use crate::editor::selection_gesture::selection_key;
use crate::editor::tool::EditorTool;
use crate::i18n::{MessageArg, Translator, use_translator};
use crate::services::IdSource;
use crate::state::{SaveStatus, SessionDriver, SessionPhase};

pub use self::autosave::MapSaveLink;
pub use self::open_map::EditorRoute;

/// A conta da barra de título, quando a guarda da sessão está no contexto e a
/// sessão está aberta; sem ela (a cena de carga, o mockup), nenhuma.
fn use_title_bar_account() -> Option<TitleBarAccount> {
    let phase = try_use_context::<Signal<SessionPhase>>();
    let driver = try_use_context::<SessionDriver>();
    let on_sign_out = use_callback(move |()| {
        let Some(driver) = driver.clone() else { return };
        spawn(async move { driver.sign_out().await });
    });
    let SessionPhase::SignedIn { user, .. } = phase?() else {
        return None;
    };
    Some(TitleBarAccount {
        username: user.username,
        on_sign_out,
    })
}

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

/// O texto do rodapé quando a camada ativa recusa desenho e seleção.
fn blocked_hint(translator: &Translator, block: &LayerBlock) -> String {
    let (key, name) = match block {
        LayerBlock::NoLayer => return translator.tr("editor-layer-blocked-none"),
        LayerBlock::Locked { name } => ("editor-layer-blocked-locked", name),
        LayerBlock::Hidden { name } => ("editor-layer-blocked-hidden", name),
    };
    translator.tr_with(key, &[("name", MessageArg::from(name.as_str()))])
}

/// As linhas do painel Camadas: de cima para baixo (o inverso do documento).
fn layer_rows(document: &MapDocument) -> Vec<LayerRow> {
    document
        .layers()
        .iter()
        .rev()
        .map(|layer| LayerRow {
            id: layer.id(),
            name: layer.name().clone(),
            visible: layer.visible(),
            locked: layer.locked(),
        })
        .collect()
}

/// A opacidade da camada ativa em 0–100; sem ativa, `None`.
fn active_opacity_percent(state: &MapEditing) -> Option<u8> {
    let layer = state.document().layer(state.active_layer()?)?;
    let percent = (layer.opacity().get() * 100.0).round();
    (0..=100_u8).find(|candidate| (f32::from(*candidate) - percent).abs() < 0.5)
}

/// O comando de cada evento do painel que é um comando só.
fn layer_command(event: LayersPanelEvent) -> Option<EditCommand> {
    Some(match event {
        LayersPanelEvent::Activate(_) | LayersPanelEvent::Create => return None,
        LayersPanelEvent::Delete(id) => EditCommand::RemoveLayer { id },
        LayersPanelEvent::Rename(id, name) => EditCommand::RenameLayer { id, name },
        LayersPanelEvent::Move { id, to_index } => EditCommand::MoveLayer { id, to_index },
        LayersPanelEvent::SetVisible(id, visible) => EditCommand::SetLayerVisible { id, visible },
        LayersPanelEvent::SetLocked(id, locked) => EditCommand::SetLayerLocked { id, locked },
        LayersPanelEvent::SetOpacity(id, opacity) => EditCommand::SetLayerOpacity { id, opacity },
    })
}

/// Cria "Camada <n>" acima da ativa (no topo, sem ativa) e a torna ativa.
fn create_layer(
    state: &mut MapEditing,
    ids: &dyn IdSource,
    base: &str,
) -> Result<(), CommandError> {
    let layers = state.document().layers();
    let taken: Vec<&str> = layers.iter().map(|layer| layer.name().as_str()).collect();
    let text = next_layer_name(base, &taken);
    let Ok(name) = LayerName::new(&text) else {
        tracing::warn!(name = %text, "new layer name out of 1..=80 chars");
        return Ok(());
    };
    let index = state
        .active_layer()
        .and_then(|active| layers.iter().position(|layer| layer.id() == active))
        .map_or(layers.len(), |below| below + 1);
    let id = ids.layer_id();
    state.execute(EditCommand::AddLayer {
        layer: Layer::floor(id, name),
        index,
    })?;
    state.set_active_layer(id);
    Ok(())
}

/// Aplica o evento do painel Camadas ao mapa em edição; a recusa do core fica
/// no log (o documento não muda).
fn apply_layer_event(
    mut editing: Signal<Option<MapEditing>>,
    ids: Option<&dyn IdSource>,
    base: &str,
    event: LayersPanelEvent,
) {
    let mut guard = editing.write();
    let Some(state) = guard.as_mut() else { return };
    let outcome = match (event, ids) {
        (LayersPanelEvent::Activate(id), _) => {
            state.set_active_layer(id);
            Ok(())
        }
        (LayersPanelEvent::Create, Some(ids)) => create_layer(state, ids, base),
        (event, _) => layer_command(event).map_or(Ok(()), |command| state.execute(command)),
    };
    if let Err(error) = outcome {
        tracing::warn!(%error, "layer change refused");
    }
}

/// O tratador do painel Camadas; sem mapa em edição, nenhum. Sem a
/// `IdSource` no contexto, criar não faz nada (e fica no log).
fn use_layer_events(editing: Signal<Option<MapEditing>>) -> Option<EventHandler<LayersPanelEvent>> {
    let translator = use_translator();
    let ids = try_use_context::<Arc<dyn IdSource>>();
    let on_event = use_callback(move |event: LayersPanelEvent| {
        if ids.is_none() && event == LayersPanelEvent::Create {
            tracing::warn!("no IdSource in the context: the layer was not created");
        }
        let base = translator.tr("editor-layers-new-base");
        apply_layer_event(editing, ids.as_deref(), &base, event);
    });
    editing.read().is_some().then_some(on_event)
}

/// O texto do rodapé: a edição parada pelo salvamento; o motivo da camada
/// recusar edição; sem eles, com seleção, como mexer nela; senão, a dica da
/// ferramenta (`None`).
fn status_hint(
    translator: &Translator,
    stopped: bool,
    block: Option<&LayerBlock>,
    has_selection: bool,
) -> Option<String> {
    if stopped {
        return Some(translator.tr("editor-save-stopped-hint"));
    }
    if let Some(block) = block {
        return Some(blocked_hint(translator, block));
    }
    has_selection.then(|| translator.tr("editor-selection-hint"))
}

/// As formas selecionadas da camada ativa e o estilo delas; sem seleção,
/// None.
fn selected_shapes(state: &MapEditing) -> Option<SelectedShapes> {
    let layer = state.document().layer(state.active_layer()?)?;
    SelectedShapes::of(layer.shapes(), state.selection())
}

/// O painel "Seleção": cada mudança vira um `SetShapeStyle` nas
/// selecionadas (um passo de undo); a recusa do core fica no log.
fn use_selection_style(mut editing: Signal<Option<MapEditing>>) -> EventHandler<StyleEdit> {
    use_callback(move |edit: StyleEdit| {
        let mut guard = editing.write();
        let Some(state) = guard.as_mut() else { return };
        let (Some(layer), Some(shown)) = (state.active_layer(), selected_shapes(state)) else {
            return;
        };
        if let Err(error) = state.execute(edit.command(shown.style, layer, shown.ids)) {
            tracing::warn!(%error, "selection style refused");
        }
    })
}

/// A moldura do editor. Com `document`, o viewport desenha o fundo, as
/// camadas visíveis e o grid dele, e o painel Grid mostra o grid; o documento
/// vira um [`MapEditing`] (refeito quando o `document` recebido muda), que
/// Ctrl+Z, Ctrl+Y, Ctrl+Shift+Z e os botões da barra de título desfazem e
/// refazem. O painel Camadas cria, apaga, renomeia, reordena, oculta, trava e
/// ajusta a opacidade por comando (id novo pela [`IdSource`] do contexto) e
/// troca a camada ativa. Retângulo e Elipse traçam por arraste (Shift =
/// quadrado/círculo), o Polígono clique a clique (fecha no primeiro ponto, no
/// duplo clique ou no Enter; Backspace tira o último ponto; Esc desiste), com
/// o snap do rodapé invertido pelo Alt e a prévia no viewport; a forma entra
/// na camada ativa por comando, com o estilo do painel "Próxima forma" e id
/// da [`IdSource`]. Camada ativa travada, oculta ou ausente desabilita as
/// formas e troca a dica do rodapé pelo motivo. A Selecionar pega formas da
/// camada ativa (clique, Shift soma/tira, caixa), move, redimensiona pelas 8
/// alças, Del apaga e Esc limpa, cada gesto um passo de undo, e o painel
/// "Seleção" repinta as selecionadas. Com `save` (a rota), o mapa se salva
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
/// no rodapé.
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
    let look = MapLook::of(map.as_deref());
    let content = map.as_deref().and_then(MapDocument::content_bounds);
    let block = editing
        .read()
        .as_ref()
        .and_then(MapEditing::active_layer_block);
    let save = saving.as_ref().map(MapSaving::status);
    let stopped = matches!(save, Some(SaveStatus::Stopped(_)));
    let editable = block.is_none() && !stopped;
    let history = use_title_bar_history(editing).filter(|_| !stopped);
    let on_layer_event = use_layer_events(editing).filter(|_| !stopped);
    let layers = map.as_deref().map(layer_rows).unwrap_or_default();
    let (active_layer, layer_opacity) = editing.read().as_ref().map_or((None, None), |state| {
        (state.active_layer(), active_opacity_percent(state))
    });
    let mut active = use_signal(EditorTool::default);
    let mut tip_shown = use_signal(|| false);
    let mut snap_on = use_signal(|| true);
    let mut next_shape = use_signal(ShapeStyle::default);
    let drawing = DrawingState::use_new();
    let selecting = SelectionState::use_new();
    use_cancel_gestures_on_change((drawing, selecting), active, editing);
    let selects = map.is_some() && editable && active() == EditorTool::Select;
    let selected = editing
        .read()
        .as_ref()
        .and_then(selected_shapes)
        .filter(|_| !stopped);
    let hint = status_hint(&translator, stopped, block.as_ref(), selected.is_some());
    let on_selection_style = use_selection_style(editing);
    let commit_shape = use_shape_commit(editing, next_shape);
    let on_shape = (map.is_some() && editable).then_some(commit_shape);
    let set_next_shape = use_callback(move |style| next_shape.set(style));
    let on_next_shape = map.is_some().then_some(set_next_shape);
    let mode = use_scene_mode();
    let view = ViewState::use_new(mode);
    let stress = StressState::use_new(mode);
    let leave = use_leave_guard(saving.clone());
    let account = leave.guard_account(use_title_bar_account());
    let path = leave.guard_path(path);
    let map_name = map
        .as_deref()
        .map(|map| map.name().as_str().to_owned())
        .unwrap_or_default();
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
            onmounted: |event| async move {
                if let Err(error) = event.set_focus(true).await {
                    tracing::warn!(?error, "editor frame did not take the focus");
                }
            },
            onkeydown: move |event| {
                if let Some(action) = navigation_action(&event.key(), event.code(), event.modifiers()) {
                    // As setas rolariam a página e Ctrl+=/− dariam zoom no WebView2.
                    event.prevent_default();
                    tip_shown.set(false);
                    view.navigate(action, content);
                    return;
                }
                if let Some(action) = history_action(&event.key(), event.modifiers()) {
                    event.prevent_default();
                    tip_shown.set(false);
                    step_history(editing, action);
                    return;
                }
                if let Some(key) = selection_key(&event.key())
                    && apply_selection_key(editing, key, editable)
                {
                    // Backspace não pode voltar a página.
                    event.prevent_default();
                    return;
                }
                if let Some(step) = drawing.key(&event.key()) {
                    // Enter não pode apertar o botão em foco; Backspace não volta.
                    event.prevent_default();
                    if let PolygonStep::Close(shape) = step {
                        commit_shape.call(shape);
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
            TitleBar { account, path, history, save }
            ToolBar {
                active: active(),
                show_tip: tip_shown(),
                shapes_disabled: !editable,
                on_select: move |tool| {
                    active.set(tool);
                    tip_shown.set(false);
                },
            }
            ViewportPane {
                view,
                scene: stress.scene.clone(),
                document: map,
                look,
                overlay,
                notice,
                tool: active(),
                drawing,
                snap_on: snap_on(),
                on_shape,
                editing,
                selecting,
                selects,
            }
            SidePanels {
                grid: look.grid,
                layers,
                active_layer,
                layer_opacity,
                on_layer_event,
                next_shape: next_shape(),
                on_next_shape,
                selection: selected,
                on_selection_style,
            }
            StatusBar {
                tool: active(),
                cursor: (view.cursor)(),
                zoom_percent: (view.camera)().zoom_percent(),
                frame_rate: stress.readout(),
                snap_on: snap_on(),
                on_navigate: move |action| view.navigate(action, content),
                on_toggle_snap: move |()| snap_on.toggle(),
                hint,
            }
            LeavePrompt { guard: leave, map_name }
        }
    }
}
