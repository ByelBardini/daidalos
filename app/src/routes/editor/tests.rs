use daidalos_core::geometry::WorldPoint;
use dioxus::prelude::*;

use super::EditorScreen;
use super::view_state::start_camera;
use crate::i18n::Translator;
use crate::launch_options::SceneMode;

fn render_screen() -> String {
    render_screen_in(None)
}

fn render_screen_in(mode: Option<SceneMode>) -> String {
    let mut dom = VirtualDom::new(|| rsx! { EditorScreen {} });
    dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
    if let Some(mode) = mode {
        dom.provide_root_context(mode);
    }
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

#[test]
fn opens_with_select_active_and_its_hint() {
    let html = render_screen();
    assert!(
        html.contains("aria-label=\"Selecionar (V)\" aria-pressed=\"true\""),
        "{html}"
    );
    assert!(
        html.contains("Clique numa forma para selecionar · arraste para selecionar em caixa"),
        "{html}"
    );
    assert!(!html.contains("tool-tip--shown"), "{html}");
}

#[test]
fn frame_parts_come_in_grid_order() {
    let html = render_screen();
    let positions: Vec<Option<usize>> = [
        "class=\"title-bar\"",
        "class=\"tool-bar\"",
        "class=\"editor-viewport\"",
        "class=\"side-panels\"",
        "class=\"status-bar\"",
    ]
    .iter()
    .map(|part| html.find(part))
    .collect();
    assert!(
        positions.iter().all(Option::is_some),
        "{positions:?}: {html}"
    );
    assert!(positions.is_sorted(), "{positions:?}: {html}");
}

#[test]
fn viewport_is_named_for_screen_readers() {
    let html = render_screen();
    assert!(
        html.contains("class=\"editor-viewport\" aria-label=\"Viewport do mapa\""),
        "{html}"
    );
}

#[test]
fn viewport_holds_the_map_svg() {
    let html = render_screen();
    let viewport = html.find("class=\"editor-viewport\"").expect("viewport");
    let svg = html.find("class=\"viewport-canvas\"").expect("map svg");
    let panels = html.find("class=\"side-panels\"").expect("panels");
    assert!(viewport < svg && svg < panels, "{html}");
}

#[test]
fn opens_at_100_percent_with_no_cell_under_the_cursor() {
    let html = render_screen();
    assert!(
        html.contains("<span class=\"status-bar__zoom-value\">100 %</span>"),
        "{html}"
    );
    assert!(
        html.contains("<span class=\"status-bar__cell\"></span>"),
        "{html}"
    );
}

#[test]
fn start_camera_is_at_the_origin_and_100_percent() {
    let camera = start_camera(SceneMode::Normal);
    assert_eq!(camera.origin(), WorldPoint::new(0.0, 0.0).expect("finite"));
    assert!((camera.zoom_percent() - 100.0).abs() < f32::EPSILON);
}

#[test]
fn stress_camera_opens_at_25_percent_one_cell_in() {
    let camera = start_camera(SceneMode::Stress);
    assert_eq!(
        camera.origin(),
        WorldPoint::new(-1.0, -1.0).expect("finite")
    );
    assert!((camera.zoom_percent() - 25.0).abs() < 1e-4);
}

#[test]
fn stress_mode_draws_the_scene_and_waits_for_frames() {
    let html = render_screen_in(Some(SceneMode::Stress));
    assert!(html.contains("class=\"stress-scene\""), "{html}");
    assert!(
        html.contains("<span class=\"status-bar__zoom-value\">25 %</span>"),
        "{html}"
    );
    assert!(html.contains("status-bar__fps\">— fps"), "{html}");
}

#[test]
fn normal_mode_has_no_scene_and_no_fps() {
    for html in [render_screen(), render_screen_in(Some(SceneMode::Normal))] {
        assert!(!html.contains("stress-scene"), "{html}");
        assert!(!html.contains("fps"), "{html}");
    }
}

#[test]
fn opens_with_snap_on_and_the_navigation_buttons() {
    let html = render_screen();
    assert!(
        html.contains("aria-pressed=\"true\" aria-label=\"Snap ligado\""),
        "{html}"
    );
    assert!(
        html.contains("aria-label=\"Enquadrar tudo (Shift+1)\""),
        "{html}"
    );
}

#[test]
fn select_tool_viewport_has_no_hand_cursor() {
    let html = render_screen();
    assert!(html.contains("class=\"editor-viewport\""), "{html}");
}

mod area_tool;
mod arrange;
mod autosave;
mod clipboard;
mod closing;
mod drawing;
mod erasing;
mod export;
mod export_area;
mod grid;
mod group_keys;
mod grouping;
mod layers_panel;
mod light_selection;
mod light_tool;
mod lighting;
mod minimap;
mod note_card;
mod note_leaving;
mod note_tool;
mod notes_panel;
mod object_selection;
mod object_tint;
mod objects;
mod opening_edit;
mod openings;
mod paint_tools;
mod painting;
mod scatter;
mod selection;
mod size_wheel;
mod texture_turn;
mod vertices;
mod wall_selection;
mod walls;

mod map_editing {
    use std::rc::Rc;

    use daidalos_core::commands::EditCommand;
    use daidalos_core::document::{
        AreaFill, Color, DocumentName, LayerId, MapDocument, Paint, ShapeId,
    };
    use daidalos_core::geometry::{ShapeGeometry, WorldPoint, WorldRect};
    use dioxus::core::{ElementId, Mutation};
    use dioxus::html::{
        Code, Location, Modifiers, PlatformEventData, SerializedHtmlEventConverter,
        SerializedKeyboardData, set_event_converter,
    };
    use dioxus::prelude::*;
    use uuid::Uuid;

    use super::super::{EditorFrame, EditorScreen};
    use crate::editor::map_editing::MapEditing;
    use crate::i18n::Translator;
    use crate::routes::library::fixtures::dom_events::{Listeners, rerender};

    fn crypt() -> MapDocument {
        MapDocument::new(DocumentName::new("Cripta").expect("valid name"))
    }

    /// Um quadrado na origem: aparece mesmo no viewport 0 × 0 do SSR.
    fn add_square() -> EditCommand {
        let corner = |at: f32| WorldPoint::new(at, at).expect("finite");
        let bounds = WorldRect::from_corners(corner(0.0), corner(2.0));
        let shape = AreaFill::new(
            ShapeId::from_uuid(Uuid::from_u128(1)),
            ShapeGeometry::rect(bounds).expect("valid rect"),
            Some(Paint::Solid(Color::rgb(0x8a, 0x82, 0x73))),
            None,
        );
        EditCommand::AddShape {
            layer: LayerId::FIRST,
            shape,
        }
    }

    /// A moldura sobre um mapa que já passou por `commands`.
    #[derive(Clone)]
    struct Prepared(Rc<Vec<EditCommand>>);

    impl PartialEq for Prepared {
        fn eq(&self, other: &Self) -> bool {
            Rc::ptr_eq(&self.0, &other.0)
        }
    }

    #[component]
    fn EditedFrame(commands: Prepared) -> Element {
        let editing = use_signal(move || {
            let mut state = MapEditing::new(crypt());
            for command in commands.0.iter().cloned() {
                state.execute(command).expect("the test command applies");
            }
            Some(state)
        });
        rsx! { EditorFrame { path: Vec::new(), editing, overlay: None } }
    }

    pub(super) fn frame_after(commands: Vec<EditCommand>) -> VirtualDom {
        let props = EditedFrameProps {
            commands: Prepared(Rc::new(commands)),
        };
        let dom = VirtualDom::new_with_props(EditedFrame, props);
        dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
        dom
    }

    fn keydown_target(dom: &mut VirtualDom) -> ElementId {
        dom.rebuild_to_vec()
            .edits
            .into_iter()
            .find_map(|edit| match edit {
                Mutation::NewEventListener { name, id } if name == "keydown" => Some(id),
                _ => None,
            })
            .expect("the frame listens to keydown")
    }

    pub(super) fn press(
        dom: &mut VirtualDom,
        target: ElementId,
        key: &str,
        modifiers: Modifiers,
    ) -> Listeners {
        set_event_converter(Box::new(SerializedHtmlEventConverter));
        let data = SerializedKeyboardData::new(
            Key::Character(key.to_owned()),
            Code::Unidentified,
            Location::Standard,
            false,
            modifiers,
            false,
        );
        let event = PlatformEventData::new(Box::new(data));
        dom.runtime()
            .handle_event("keydown", Event::new(Rc::new(event), true), target);
        rerender(dom)
    }

    fn button<'html>(html: &'html str, label: &str) -> &'html str {
        html.split("<button")
            .find(|piece| piece.contains(label))
            .expect("the button is rendered")
    }

    fn square_drawn(html: &str) -> bool {
        html.contains("<rect x=\"0\" y=\"0\" width=\"140\" height=\"140\" fill=\"#8a8273\"")
    }

    #[test]
    fn ctrl_z_undoes_the_last_command_and_ctrl_y_redoes_it() {
        let mut dom = frame_after(vec![add_square()]);
        let frame = keydown_target(&mut dom);
        let html = dioxus_ssr::render(&dom);
        assert!(square_drawn(&html), "{html}");
        assert!(
            !button(&html, "Desfazer (Ctrl+Z)").contains(" disabled"),
            "{html}"
        );

        press(&mut dom, frame, "z", Modifiers::CONTROL);
        let html = dioxus_ssr::render(&dom);
        assert!(!square_drawn(&html), "{html}");
        assert!(
            button(&html, "Desfazer (Ctrl+Z)").contains(" disabled"),
            "{html}"
        );
        assert!(
            !button(&html, "Refazer (Ctrl+Y)").contains(" disabled"),
            "{html}"
        );

        press(&mut dom, frame, "y", Modifiers::CONTROL);
        assert!(square_drawn(&dioxus_ssr::render(&dom)));
    }

    #[test]
    fn ctrl_shift_z_redoes() {
        let mut dom = frame_after(vec![add_square()]);
        let frame = keydown_target(&mut dom);
        press(&mut dom, frame, "z", Modifiers::CONTROL);
        press(&mut dom, frame, "Z", Modifiers::CONTROL | Modifiers::SHIFT);
        assert!(square_drawn(&dioxus_ssr::render(&dom)));
    }

    #[test]
    fn plain_z_does_not_undo() {
        let mut dom = frame_after(vec![add_square()]);
        let frame = keydown_target(&mut dom);
        press(&mut dom, frame, "z", Modifiers::empty());
        assert!(square_drawn(&dioxus_ssr::render(&dom)));
    }

    #[test]
    fn locked_active_layer_disables_the_shapes_and_says_why() {
        let lock = EditCommand::SetLayerLocked {
            id: LayerId::FIRST,
            locked: true,
        };
        let mut dom = frame_after(vec![lock]);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(
            button(&html, "Retângulo (R)").contains(" disabled"),
            "{html}"
        );
        assert!(
            !button(&html, "Selecionar (V)").contains(" disabled"),
            "{html}"
        );
        assert!(
            html.contains(
                "<span class=\"status-bar__hint\">A camada “Chão” está travada: destrave para desenhar ou selecionar.</span>"
            ),
            "{html}"
        );
    }

    #[test]
    fn hidden_active_layer_says_so() {
        let hide = EditCommand::SetLayerVisible {
            id: LayerId::FIRST,
            visible: false,
        };
        let mut dom = frame_after(vec![hide]);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(
            html.contains("A camada “Chão” está oculta: mostre para desenhar ou selecionar."),
            "{html}"
        );
        assert!(!html.contains("map-layer"), "{html}");
    }

    #[test]
    fn map_without_layers_asks_for_one() {
        let remove = |id| EditCommand::RemoveLayer { id };
        let every_layer = [
            LayerId::FIRST,
            LayerId::SECOND,
            LayerId::THIRD,
            LayerId::FOURTH,
            LayerId::FIFTH,
        ];
        let mut dom = frame_after(every_layer.map(remove).to_vec());
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains("Crie uma camada para desenhar."), "{html}");
        assert!(
            button(&html, "Polígono (P)").contains(" disabled"),
            "{html}"
        );
    }

    #[test]
    fn screen_with_a_document_draws_its_layers_with_free_shapes() {
        let mut map = crypt();
        add_square()
            .apply(&mut map)
            .expect("the floor takes the square");
        let mut dom = VirtualDom::new_with_props(
            EditorScreen,
            super::super::EditorScreenProps::builder()
                .document(Some(map))
                .build(),
        );
        dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(square_drawn(&html), "{html}");
        assert!(
            !button(&html, "Retângulo (R)").contains(" disabled"),
            "{html}"
        );
        assert!(
            button(&html, "Desfazer (Ctrl+Z)").contains(" disabled"),
            "{html}"
        );
    }

    /// Guarda o sinal do documento que a tela recebe, para o teste trocá-lo.
    #[derive(Clone, Default)]
    struct DocumentHandle(Rc<std::cell::RefCell<Option<Signal<MapDocument>>>>);

    impl PartialEq for DocumentHandle {
        fn eq(&self, other: &Self) -> bool {
            Rc::ptr_eq(&self.0, &other.0)
        }
    }

    #[component]
    fn ReloadableScreen(handle: DocumentHandle) -> Element {
        let document = use_signal(|| {
            let mut map = crypt();
            add_square()
                .apply(&mut map)
                .expect("the floor takes the square");
            map
        });
        handle.0.replace(Some(document));
        rsx! { EditorScreen { document: Some(document()) } }
    }

    pub(super) async fn settle(dom: &mut VirtualDom) {
        for _ in 0..3 {
            dom.render_immediate_to_vec();
            let wait = dom.wait_for_work();
            let _ = tokio::time::timeout(std::time::Duration::from_millis(20), wait).await;
        }
        dom.render_immediate_to_vec();
    }

    #[tokio::test]
    async fn a_new_document_from_the_route_starts_a_fresh_edit() {
        let handle = DocumentHandle::default();
        let props = ReloadableScreenProps {
            handle: handle.clone(),
        };
        let mut dom = VirtualDom::new_with_props(ReloadableScreen, props);
        dom.provide_root_context(Translator::pt_br().expect("the embedded pt-BR files load"));
        dom.rebuild_in_place();
        settle(&mut dom).await;
        assert!(square_drawn(&dioxus_ssr::render(&dom)));

        let mut document = handle.0.borrow().expect("the screen rendered");
        dom.in_runtime(|| document.set(crypt()));
        settle(&mut dom).await;
        let html = dioxus_ssr::render(&dom);
        assert!(!square_drawn(&html), "{html}");
        assert!(html.contains("class=\"map-layer\""), "{html}");
    }
}
