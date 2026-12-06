use super::*;

fn render_icon(name: IconName) -> String {
    let mut dom = VirtualDom::new_with_props(Icon, IconProps { name });
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

#[test]
fn svg_uses_current_color_and_is_hidden_from_screen_readers() {
    let html = render_icon(IconName::Undo);
    assert!(html.starts_with("<svg"), "{html}");
    assert!(html.contains("stroke=\"currentColor\""), "{html}");
    assert!(html.contains("aria-hidden=\"true\""), "{html}");
    assert!(html.contains("viewBox=\"0 0 24 24\""), "{html}");
}

#[test]
fn every_icon_draws_its_paths() {
    for name in IconName::ALL {
        let html = render_icon(name);
        let paths = html.matches("<path").count();
        assert_eq!(paths, name.strokes().len(), "{name:?}: {html}");
    }
}

#[test]
fn auth_icons_are_listed_and_hidden_from_screen_readers() {
    let auth_icons = [
        IconName::Eye,
        IconName::EyeOff,
        IconName::LogOut,
        IconName::CircleAlert,
        IconName::Info,
    ];
    for name in auth_icons {
        assert!(IconName::ALL.contains(&name), "{name:?} missing from ALL");
        let html = render_icon(name);
        assert!(html.starts_with("<svg"), "{name:?}: {html}");
        assert!(html.contains("aria-hidden=\"true\""), "{name:?}: {html}");
    }
}

#[test]
fn library_icons_are_listed_and_draw_a_path() {
    let library_icons = [
        IconName::Folder,
        IconName::Library,
        IconName::Search,
        IconName::MoreHorizontal,
        IconName::Trash,
        IconName::Tag,
        IconName::ChevronRight,
        IconName::ChevronDown,
        IconName::Restore,
        IconName::Check,
        IconName::Close,
    ];
    for name in library_icons {
        assert!(IconName::ALL.contains(&name), "{name:?} missing from ALL");
        let html = render_icon(name);
        assert!(
            html.contains("<path d=\"M") || html.contains("<path d=\"m"),
            "{name:?}: {html}"
        );
    }
}

#[test]
fn editor_shape_and_layer_icons_are_listed_and_draw_a_path() {
    let editor_icons = [
        IconName::Hand,
        IconName::Rectangle,
        IconName::Ellipse,
        IconName::Polygon,
        IconName::Lock,
        IconName::Unlock,
        IconName::Grip,
        IconName::Minus,
        IconName::Fit,
        IconName::Origin,
    ];
    for name in editor_icons {
        assert!(IconName::ALL.contains(&name), "{name:?} missing from ALL");
        let html = render_icon(name);
        assert!(html.contains("<path d=\"M"), "{name:?}: {html}");
    }
}

#[test]
fn filled_stroke_is_painted_not_outlined() {
    let html = render_icon(IconName::PaintCell);
    assert!(
        html.contains("d=\"M9 9h6v6H9Z\" fill=\"currentColor\" stroke=\"none\""),
        "{html}"
    );
}
