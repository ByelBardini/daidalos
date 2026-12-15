//! A borda tracejada da área de exportação, por cima do mapa: guia só do
//! editor, nunca sai no arquivo. No modo de marcar, com as 8 alças.

use daidalos_core::document::ExportArea;
use dioxus::prelude::*;

use crate::editor::camera::{Camera, CameraError};
use crate::editor::selection_gesture::SelectionHandle;

/// Lado da alça na tela, em pixels (o das alças da seleção).
const HANDLE_PX: f32 = 8.0;

/// A área na tela: canto, tamanho e o centro das 8 alças.
struct ScreenArea {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    handles: Vec<(f32, f32)>,
}

impl ScreenArea {
    fn of(camera: Camera, area: ExportArea) -> Result<Self, CameraError> {
        let bounds = area.bounds();
        let min = camera.world_to_screen(bounds.min())?;
        let max = camera.world_to_screen(bounds.max())?;
        let center = |handle: SelectionHandle| {
            let at = camera.world_to_screen(handle.position(bounds)?)?;
            Ok::<_, CameraError>((at.x(), at.y()))
        };
        Ok(Self {
            x: min.x(),
            y: min.y(),
            width: max.x() - min.x(),
            height: max.y() - min.y(),
            handles: SelectionHandle::ALL
                .map(center)
                .into_iter()
                .collect::<Result<_, _>>()?,
        })
    }
}

/// A borda de `area`; com `handles`, as alças por onde ela se ajusta.
#[component]
pub(super) fn ExportAreaOutline(
    camera: Camera,
    area: ExportArea,
    #[props(default)] handles: bool,
) -> Element {
    let screen = match ScreenArea::of(camera, area) {
        Ok(screen) => screen,
        Err(error) => {
            tracing::warn!(%error, "export area outside the representable world");
            return rsx! {};
        }
    };
    let corners = if handles { screen.handles } else { Vec::new() };
    let half = HANDLE_PX / 2.0;
    rsx! {
        g { class: "export-area",
            rect {
                class: "export-area-outline",
                x: "{screen.x}",
                y: "{screen.y}",
                width: "{screen.width}",
                height: "{screen.height}",
            }
            for (index, (x, y)) in corners.into_iter().enumerate() {
                rect {
                    key: "{index}",
                    class: "export-area-handle",
                    x: "{x - half}",
                    y: "{y - half}",
                    width: "{HANDLE_PX}",
                    height: "{HANDLE_PX}",
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use daidalos_core::commands::EditCommand;
    use daidalos_core::document::{DocumentName, GridSettings, MapDocument};
    use daidalos_core::geometry::{CellCoord, PixelsPerCell, WorldPoint};

    use super::*;
    use crate::editor::camera::ViewportSize;
    use crate::editor::export_area_gesture::ExportAreaDraft;
    use crate::editor::viewport::Viewport;

    fn area(columns: u32) -> ExportArea {
        ExportArea::new(CellCoord::new(1, 2), columns, 3).expect("valid area")
    }

    #[component]
    fn Scene(marked: Option<u32>, marking: Option<ExportAreaDraft>) -> Element {
        let mut document = MapDocument::new(DocumentName::new("Cripta").expect("valid name"));
        let command = EditCommand::SetExportArea {
            area: marked.map(area),
        };
        command.apply(&mut document).expect("the area is set");
        let origin = WorldPoint::new(0.0, 0.0).expect("finite");
        rsx! {
            Viewport {
                camera: Camera::new(origin, PixelsPerCell::DEFAULT),
                size: ViewportSize::new(700.0, 700.0).expect("valid size"),
                grid: GridSettings::default(),
                document: Some(Rc::new(document)),
                marking,
            }
        }
    }

    fn render(marked: Option<u32>, marking: Option<ExportAreaDraft>) -> String {
        let mut dom = VirtualDom::new_with_props(Scene, SceneProps { marked, marking });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    const BORDER: &str = "<rect class=\"export-area-outline\"";

    #[test]
    fn a_map_with_an_area_shows_its_border_without_handles() {
        let html = render(Some(4), None);
        let border = format!("{BORDER} x=\"70\" y=\"140\" width=\"280\" height=\"210\"");
        assert!(html.contains(&border), "{html}");
        assert!(!html.contains("export-area-handle"), "{html}");
    }

    #[test]
    fn a_map_without_area_has_no_border() {
        let html = render(None, None);
        assert!(!html.contains("export-area"), "{html}");
    }

    #[test]
    fn while_marking_the_draft_replaces_the_area_and_has_8_handles() {
        let html = render(Some(4), Some(ExportAreaDraft::new(Some(area(2)))));
        assert!(html.contains("width=\"140\" height=\"210\""), "{html}");
        assert!(!html.contains("width=\"280\""), "{html}");
        assert_eq!(html.matches("class=\"export-area-handle\"").count(), 8);
        let empty = render(Some(4), Some(ExportAreaDraft::new(None)));
        assert!(!empty.contains("export-area"), "{empty}");
    }
}
