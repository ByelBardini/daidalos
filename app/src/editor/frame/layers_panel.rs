//! Painel Camadas: a lista de cima para baixo com alça, nome (clique ativa,
//! duplo clique renomeia no lugar), olho e cadeado; apagar e criar no título;
//! a opacidade da ativa embaixo; o "+" pergunta o tipo da camada. O painel só emite [`LayersPanelEvent`]: quem
//! o monta traduz em comando do core (undo/redo).

use daidalos_core::document::{LayerId, LayerName, Opacity};
use dioxus::prelude::*;

use crate::components::{
    ActionMenu, ActionMenuItem, Icon, IconButton, IconButtonSize, IconName, PanelSection,
};
use crate::editor::map_editing::LayerKind;
use crate::i18n::{MessageArg, Translator, use_translator};

/// Uma linha do painel: o que a lista mostra de uma camada.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::LayerRow;
/// use daidalos_app::editor::map_editing::LayerKind;
/// use daidalos_core::document::{LayerId, LayerName};
///
/// let row = LayerRow { id: LayerId::FIRST, name: LayerName::new("Chão")?, kind: LayerKind::Floor, visible: true, locked: false };
/// assert!(row.visible && !row.locked);
/// # Ok::<(), daidalos_core::document::LayerNameError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayerRow {
    /// A camada.
    pub id: LayerId,
    /// O nome mostrado.
    pub name: LayerName,
    /// O tipo da camada, mostrado na linha.
    pub kind: LayerKind,
    /// Se aparece no mapa.
    pub visible: bool,
    /// Se recusa desenho e seleção.
    pub locked: bool,
}

/// O que o usuário pediu no painel; cada um vira um comando do core (ou a
/// troca da camada ativa).
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::LayersPanelEvent;
/// use daidalos_app::editor::map_editing::LayerKind;
/// use daidalos_core::document::LayerId;
///
/// let create = LayersPanelEvent::Create(LayerKind::Walls);
/// assert_ne!(create, LayersPanelEvent::Delete(LayerId::FIRST));
/// ```
#[derive(Debug, Clone, PartialEq)]
pub enum LayersPanelEvent {
    /// Torna a camada ativa.
    Activate(LayerId),
    /// Cria uma camada do tipo escolhido no "+", acima da ativa (no topo, sem
    /// ativa).
    Create(LayerKind),
    /// Apaga a camada.
    Delete(LayerId),
    /// Troca o nome da camada (já validado e diferente do atual).
    Rename(LayerId, LayerName),
    /// Leva a camada para `to_index` do documento (0 = embaixo).
    Move {
        /// A camada arrastada.
        id: LayerId,
        /// A posição final no documento.
        to_index: usize,
    },
    /// Mostra ou oculta a camada.
    SetVisible(LayerId, bool),
    /// Trava ou destrava a camada.
    SetLocked(LayerId, bool),
    /// Troca a opacidade da camada.
    SetOpacity(LayerId, Opacity),
}

/// "Camada <n>" com o menor `n` ≥ 2 que nenhum nome de `taken` usa.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::next_layer_name;
///
/// assert_eq!(next_layer_name("Camada", &["Chão", "Camada 2"]), "Camada 3");
/// assert_eq!(next_layer_name("Camada", &["Chão"]), "Camada 2");
/// ```
#[must_use]
pub fn next_layer_name(base: &str, taken: &[&str]) -> String {
    // Com `taken.len()` nomes, algum número até `len + 2` está livre.
    (2..=taken.len() + 2)
        .map(|number| format!("{base} {number}"))
        .find(|name| !taken.contains(&name.as_str()))
        .unwrap_or_else(|| base.to_owned())
}

/// O índice do documento (0 = embaixo) de quem é solto sobre a linha
/// `to_row` (0 = a de cima) de uma lista de `count` camadas.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::drop_index;
///
/// assert_eq!(drop_index(2, 3), 0);
/// assert_eq!(drop_index(0, 3), 2);
/// ```
#[must_use]
pub const fn drop_index(to_row: usize, count: usize) -> usize {
    count.saturating_sub(1).saturating_sub(to_row)
}

/// O painel Camadas. `layers` vem de cima para baixo (o inverso da ordem do
/// documento); `opacity` é a da ativa, 0–100. Sem `on_event` (sem documento)
/// o "+" fica desabilitado.
///
/// # Examples
///
/// ```
/// use daidalos_app::editor::frame::LayersPanel;
/// use daidalos_app::i18n::Translator;
/// use dioxus::prelude::*;
///
/// let mut dom = VirtualDom::new(|| rsx! { LayersPanel { layers: Vec::new() } });
/// dom.provide_root_context(Translator::pt_br().expect("pt-BR loads"));
/// dom.rebuild_in_place();
/// assert!(dioxus_ssr::render(&dom).contains("Nenhuma camada."));
/// ```
#[component]
pub fn LayersPanel(
    layers: Vec<LayerRow>,
    #[props(default)] active: Option<LayerId>,
    #[props(default)] opacity: Option<u8>,
    #[props(default)] on_event: Option<EventHandler<LayersPanelEvent>>,
) -> Element {
    let translator = use_translator();
    let emit = move |event: LayersPanelEvent| {
        if let Some(on_event) = on_event {
            on_event.call(event);
        }
    };
    let active_row = layers.iter().find(|row| Some(row.id) == active).cloned();
    rsx! {
        PanelSection {
            title: translator.tr("editor-panel-layers"),
            action: rsx! {
                span { class: "panel-section__actions",
                    if !layers.is_empty() {
                        DeleteLayerButton { active_row: active_row.clone(), on_event: emit }
                    }
                    NewLayerButton { disabled: on_event.is_none(), on_event: emit }
                }
            },
            if layers.is_empty() {
                p { class: "panel-empty", {translator.tr("editor-layers-empty")} }
                p { class: "panel-empty panel-empty--detail", {translator.tr("editor-layers-empty-detail")} }
            } else {
                LayerList { layers, active, on_event: emit }
                if let (Some(row), Some(percent)) = (active_row, opacity) {
                    OpacityControl { row, percent, on_event: emit }
                }
            }
        }
    }
}

/// O "+" do título: abre o menu "Camada de chão" / "Camada de paredes" / "Camada de
/// objetos"; Esc ou o clique fora fecham sem criar.
#[component]
fn NewLayerButton(disabled: bool, on_event: EventHandler<LayersPanelEvent>) -> Element {
    let translator = use_translator();
    let mut open = use_signal(|| false);
    let item = |key: &str, kind: LayerKind| ActionMenuItem {
        label: translator.tr(key),
        shortcut: None,
        destructive: false,
        on_select: EventHandler::new(move |()| {
            open.set(false);
            on_event.call(LayersPanelEvent::Create(kind));
        }),
    };
    let items = vec![
        item("editor-layers-new-floor", LayerKind::Floor),
        item("editor-layers-new-walls", LayerKind::Walls),
        item("editor-layers-new-objects", LayerKind::Objects),
    ];
    rsx! {
        span { class: "layers-new",
            IconButton {
                icon: IconName::Plus,
                aria_label: translator.tr("editor-layers-new"),
                disabled,
                size: IconButtonSize::Small,
                onclick: move |_| open.toggle(),
            }
            if open() {
                div { class: "menu-dismiss", onclick: move |_| open.set(false) }
                ActionMenu {
                    label: translator.tr("editor-layers-new-menu"),
                    items,
                    on_close: move |()| open.set(false),
                }
            }
        }
    }
}

/// O `Trash` do título: apaga a ativa (sem confirmação, o undo desfaz).
#[component]
fn DeleteLayerButton(
    active_row: Option<LayerRow>,
    on_event: EventHandler<LayersPanelEvent>,
) -> Element {
    let translator = use_translator();
    let label = active_row.as_ref().map_or_else(
        || translator.tr("editor-layers-delete-none"),
        |row| named(&translator, "editor-layers-delete", &row.name),
    );
    let target = active_row.as_ref().map(|row| row.id);
    rsx! {
        IconButton {
            icon: IconName::Trash,
            aria_label: label,
            disabled: target.is_none(),
            size: IconButtonSize::Small,
            onclick: move |_| {
                if let Some(id) = target {
                    on_event.call(LayersPanelEvent::Delete(id));
                }
            },
        }
    }
}

/// A lista. Arrastar uma linha e soltar sobre outra leva a camada arrastada
/// para a posição da outra; duplo clique no nome abre o campo de renomear.
#[component]
fn LayerList(
    layers: Vec<LayerRow>,
    active: Option<LayerId>,
    on_event: EventHandler<LayersPanelEvent>,
) -> Element {
    let translator = use_translator();
    let mut dragged = use_signal(|| None::<LayerId>);
    let mut renaming = use_signal(|| None::<LayerId>);
    let count = layers.len();
    let rows = layers.into_iter().enumerate().map(|(row_index, row)| {
        let target = row.id;
        rsx! {
            LayerItem {
                key: "{row.id.as_uuid()}",
                is_active: active == Some(row.id),
                is_renaming: renaming() == Some(row.id),
                row,
                on_event,
                on_rename: move |open: bool| renaming.set(open.then_some(target)),
                on_drag: move |started: bool| dragged.set(started.then_some(target)),
                on_drop: move |()| {
                    let Some(id) = dragged.take() else { return };
                    if id != target {
                        on_event.call(LayersPanelEvent::Move { id, to_index: drop_index(row_index, count) });
                    }
                },
            }
        }
    });
    rsx! {
        ul { class: "layer-list", aria_label: translator.tr("editor-layers-list"), {rows} }
    }
}

/// Uma linha: alça, nome (ou o campo de renomear), olho e cadeado.
#[component]
fn LayerItem(
    row: LayerRow,
    is_active: bool,
    is_renaming: bool,
    on_event: EventHandler<LayersPanelEvent>,
    on_rename: EventHandler<bool>,
    on_drag: EventHandler<bool>,
    on_drop: EventHandler<()>,
) -> Element {
    let translator = use_translator();
    let id = row.id;
    rsx! {
        li {
            class: row_class(is_active, row.visible, is_renaming),
            aria_current: is_active.then_some("true"),
            draggable: (!is_renaming).to_string(),
            ondragstart: move |_| on_drag.call(true),
            ondragend: move |_| on_drag.call(false),
            ondragover: move |event: DragEvent| event.prevent_default(),
            ondrop: move |event: DragEvent| {
                event.prevent_default();
                on_drop.call(());
            },
            span { class: "layer-row__grip", title: translator.tr("editor-layers-grip"),
                Icon { name: IconName::Grip }
            }
            if is_renaming {
                LayerNameField { row: row.clone(), on_event, on_done: move |()| on_rename.call(false) }
            } else {
                span {
                    class: "layer-row__name",
                    title: row.name.as_str().to_owned(),
                    onclick: move |_| on_event.call(LayersPanelEvent::Activate(id)),
                    ondoubleclick: move |_| on_rename.call(true),
                    {row.name.as_str().to_owned()}
                }
                span {
                    class: "layer-row__kind",
                    style: "font-size: 11px; color: var(--color-placeholder)",
                    {translator.tr(kind_key(row.kind))}
                }
                LayerToggles { row: row.clone(), on_event }
            }
        }
    }
}

const fn kind_key(kind: LayerKind) -> &'static str {
    match kind {
        LayerKind::Floor => "editor-layers-kind-floor",
        LayerKind::Walls => "editor-layers-kind-walls",
        LayerKind::Objects => "editor-layers-kind-objects",
        LayerKind::Lighting => "editor-layers-kind-lighting",
    }
}

fn row_class(active: bool, visible: bool, renaming: bool) -> String {
    let mut class = String::from("layer-row");
    for (on, modifier) in [
        (active, " layer-row--active"),
        (!visible, " layer-row--hidden"),
        (renaming, " layer-row--renaming"),
    ] {
        if on {
            class.push_str(modifier);
        }
    }
    class
}

/// O olho e o cadeado da linha.
#[component]
fn LayerToggles(row: LayerRow, on_event: EventHandler<LayersPanelEvent>) -> Element {
    let translator = use_translator();
    let LayerRow {
        id,
        name,
        visible,
        locked,
        ..
    } = row;
    let (eye, eye_key) = if visible {
        (IconName::Eye, "editor-layers-hide")
    } else {
        (IconName::EyeOff, "editor-layers-show")
    };
    let (lock, lock_key) = if locked {
        (IconName::Lock, "editor-layers-unlock")
    } else {
        (IconName::Unlock, "editor-layers-lock")
    };
    rsx! {
        IconButton {
            icon: eye,
            aria_label: named(&translator, eye_key, &name),
            size: IconButtonSize::Small,
            onclick: move |_| on_event.call(LayersPanelEvent::SetVisible(id, !visible)),
        }
        IconButton {
            icon: lock,
            aria_label: named(&translator, lock_key, &name),
            size: IconButtonSize::Small,
            onclick: move |_| on_event.call(LayersPanelEvent::SetLocked(id, !locked)),
        }
    }
}

/// O id do campo de renomear (só um aberto por vez).
const NAME_FIELD_ID: &str = "layer-name-field";

/// O nome que o texto do campo pede: `None` quando inválido ou igual ao atual.
fn renamed_to(current: &LayerName, text: &str) -> Option<LayerName> {
    LayerName::new(text).ok().filter(|name| name != current)
}

/// O campo no lugar do nome, com o texto selecionado. Enter ou perder o foco
/// confirma (inválido ou igual desiste sem evento); Esc desiste. As teclas não
/// sobem para a moldura (V no campo não troca a ferramenta).
#[component]
fn LayerNameField(
    row: LayerRow,
    on_event: EventHandler<LayersPanelEvent>,
    on_done: EventHandler<()>,
) -> Element {
    let translator = use_translator();
    let initial = row.name.as_str().to_owned();
    let mut text = use_signal(move || initial);
    let mut finished = use_signal(|| false);
    use_effect(|| {
        document::eval(&format!(
            "const field = document.getElementById('{NAME_FIELD_ID}'); field?.focus(); field?.select();"
        ));
    });
    let id = row.id;
    let (key_name, blur_name) = (row.name.clone(), row.name);
    let mut finish = move |current: Option<&LayerName>| {
        if finished() {
            return;
        }
        finished.set(true);
        let renamed = current.and_then(|current| renamed_to(current, &text.read()));
        if let Some(name) = renamed {
            on_event.call(LayersPanelEvent::Rename(id, name));
        }
        on_done.call(());
    };
    rsx! {
        input {
            class: "text-input",
            id: NAME_FIELD_ID,
            r#type: "text",
            aria_label: translator.tr("editor-layers-name"),
            value: text(),
            oninput: move |event: FormEvent| text.set(event.value()),
            onkeydown: move |event: KeyboardEvent| {
                event.stop_propagation();
                match event.key() {
                    Key::Enter => finish(Some(&key_name)),
                    Key::Escape => finish(None),
                    _ => {}
                }
            },
            onblur: move |_| finish(Some(&blur_name)),
        }
    }
}

/// A opacidade da ativa: o número acompanha o arraste, o comando sai ao
/// soltar (`change`), não a cada passo.
#[component]
fn OpacityControl(row: LayerRow, percent: u8, on_event: EventHandler<LayersPanelEvent>) -> Element {
    let translator = use_translator();
    let mut dragging = use_signal(|| None::<u8>);
    let shown = dragging().unwrap_or(percent);
    let id = row.id;
    rsx! {
        div { class: "layer-opacity",
            span { {translator.tr("editor-layers-opacity")} }
            input {
                class: "slider",
                r#type: "range",
                min: "0",
                max: "100",
                step: "1",
                value: "{shown}",
                style: "--slider-fill: {shown}%",
                aria_label: named(&translator, "editor-layers-opacity-of", &row.name),
                oninput: move |event: FormEvent| dragging.set(parse_percent(&event.value())),
                onchange: move |event: FormEvent| {
                    dragging.set(None);
                    if let Some(opacity) = parse_percent(&event.value()).and_then(percent_opacity) {
                        on_event.call(LayersPanelEvent::SetOpacity(id, opacity));
                    }
                },
                // As setas mudam o valor aqui; na moldura moveriam a vista.
                onkeydown: move |event: KeyboardEvent| event.stop_propagation(),
            }
            span { class: "slider__value mono",
                {translator.tr_with("editor-layers-opacity-value", &[("percent", MessageArg::from(f64::from(shown)))])}
            }
        }
    }
}

/// O valor do `input[type=range]` ("40") em 0–100; fora disso, `None`.
fn parse_percent(value: &str) -> Option<u8> {
    value
        .trim()
        .parse::<u8>()
        .ok()
        .filter(|percent| *percent <= 100)
}

fn percent_opacity(percent: u8) -> Option<Opacity> {
    Opacity::new(f32::from(percent) / 100.0).ok()
}

/// "Ocultar “Chão”": a mensagem `key` com o nome da camada.
fn named(translator: &Translator, key: &str, name: &LayerName) -> String {
    translator.tr_with(key, &[("name", MessageArg::from(name.as_str()))])
}

#[cfg(test)]
mod tests;
