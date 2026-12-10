//! A ferramenta Área de luz ligada à tela: o traço é o das formas (`drawing`,
//! com a ferramenta que a forma da barra aponta) e o que fica pronto vira um
//! `AddAreas` na camada ativa (um passo de undo).

use std::sync::Arc;

use daidalos_core::commands::EditCommand;
use dioxus::prelude::*;

use super::{DrawingState, Drawn};
use crate::editor::area_drawing::{AreaBrush, AreaEffectKind};
use crate::editor::frame::{AreaBar, AreaShapeChoice};
use crate::editor::light_placing::stepped_radius;
use crate::editor::light_selection::AreaEdit;
use crate::editor::map_editing::MapEditing;
use crate::editor::paint_settings::SizeStep;
use crate::editor::tool::EditorTool;
use crate::i18n::Translator;
use crate::services::IdSource;

/// A próxima área e o destino do traço pronto.
#[derive(Clone, Copy, PartialEq)]
pub(in super::super) struct AreaToolState {
    brush: Signal<AreaBrush>,
    place: EventHandler<Drawn>,
    drawing: DrawingState,
}

/// Põe a área traçada na camada ativa; a recusa do core fica no log.
fn add_area(
    mut editing: Signal<Option<MapEditing>>,
    brush: AreaBrush,
    ids: &dyn IdSource,
    drawn: Drawn,
) {
    let Drawn::Shape(geometry) = drawn else {
        return;
    };
    let mut guard = editing.write();
    let Some(state) = guard.as_mut() else { return };
    let Some(layer) = state.active_layer() else {
        return;
    };
    let areas = vec![brush.area(ids.area_id(), geometry)];
    if let Err(error) = state.execute(EditCommand::AddAreas { layer, areas }) {
        tracing::warn!(%error, "area refused");
    }
}

impl AreaToolState {
    /// O id vem da [`IdSource`] do contexto; sem ela, o traço não entra.
    pub(in super::super) fn use_new(
        editing: Signal<Option<MapEditing>>,
        drawing: DrawingState,
    ) -> Self {
        let brush = use_signal(AreaBrush::default);
        let ids = use_hook(try_consume_context::<Arc<dyn IdSource>>);
        let place = use_callback(move |drawn| {
            let Some(ids) = ids.as_deref() else {
                tracing::warn!("no id source; area not added");
                return;
            };
            add_area(editing, *brush.peek(), ids, drawn);
        });
        Self {
            brush,
            place,
            drawing,
        }
    }

    /// A ferramenta que o traço segue: com a Área de luz, a da forma da barra.
    pub(in super::super) fn stroke_tool(self, active: EditorTool) -> EditorTool {
        if active == EditorTool::AreaLight {
            self.brush.read().shape.drawing_tool()
        } else {
            active
        }
    }

    /// O destino do traço pronto: com a Área de luz, uma área; senão, `other`.
    /// É um callback só, que decide na hora: trocar o handler passado ao
    /// viewport faria o Dioxus reapontar o antigo para o novo.
    pub(in super::super) fn use_commit(
        self,
        active: Signal<EditorTool>,
        other: EventHandler<Drawn>,
    ) -> EventHandler<Drawn> {
        use_callback(move |drawn| {
            if *active.peek() == EditorTool::AreaLight {
                self.place.call(drawn);
            } else {
                other.call(drawn);
            }
        })
    }

    /// Um passo de Shift+roda no raio da próxima área; só a de luz tem raio.
    pub(super) fn step(mut self, step: SizeStep) {
        if self.brush.peek().tint.kind != AreaEffectKind::Light {
            return;
        }
        let glow = stepped_radius(self.brush.peek().tint.glow, step);
        self.brush.write().tint.glow = glow;
    }

    /// A dica do rodapé: o polígono pede cliques, não arraste.
    pub(in super::super) fn hint(self, translator: &Translator) -> Option<String> {
        let tool = self.brush.read().shape.drawing_tool();
        (tool == EditorTool::Polygon).then(|| translator.tr(tool.hint_key()))
    }

    /// A barra "Próxima área"; trocar a forma desiste do traço em curso.
    pub(in super::super) fn bar(mut self, translator: &Translator) -> Element {
        let brush = *self.brush.read();
        let drawing = self.drawing;
        rsx! {
            AreaBar {
                title: translator.tr("area-bar-next"),
                tint: brush.tint,
                on_change: move |edit: AreaEdit| {
                    let next = edit.tinted(self.brush.peek().tint);
                    self.brush.write().tint = next;
                },
                shapes: rsx! {
                    AreaShapeChoice {
                        shape: brush.shape,
                        on_pick: move |shape| {
                            if shape != self.brush.peek().shape {
                                drawing.cancel();
                                self.brush.write().shape = shape;
                            }
                        },
                    }
                },
            }
        }
    }
}
