//! O formato Lorkarium no diálogo, pelas telas do plano.

use daidalos_core::document::{
    AreaEffect, AreaId, Color, LightArea, LightId, LightSource, Opening, OpeningId, OpeningKind,
    OpeningSprite, OpeningWidth, Paint, PointLight, SegmentFraction, Wall, WallId, WallThickness,
};
use daidalos_core::geometry::{ShapeGeometry, WorldPoint, WorldRect};
use uuid::Uuid;

use super::*;

fn point(x: f32, y: f32) -> WorldPoint {
    WorldPoint::new(x, y).expect("inside the world")
}

fn lorkarium(map: MapDocument, pixels: f32) -> String {
    render_with(map, memory(FormatChoice::Lorkarium, pixels), false)
}

/// Uma parede com uma porta e uma janela: 3 trechos, 1 porta, 1 janela.
fn add_wall(map: &mut MapDocument) {
    let opening = |n: u128, kind, center| Opening {
        id: OpeningId::from_uuid(Uuid::from_u128(n)),
        kind,
        segment: 0,
        center: SegmentFraction::new(center).expect("a fraction"),
        width: OpeningWidth::DEFAULT,
        sprite: OpeningSprite::default_for(kind),
        open: false,
        flip_x: false,
        flip_y: false,
    };
    let wall = Wall::new(
        WallId::from_uuid(Uuid::from_u128(20)),
        vec![point(1.0, 1.0), point(11.0, 1.0)],
        false,
        WallThickness::DEFAULT,
        Paint::Solid(Color::rgb(0, 0, 0)),
        vec![
            opening(21, OpeningKind::Door, 0.25),
            opening(22, OpeningKind::Window, 0.75),
        ],
    )
    .expect("a valid wall");
    let layer = LayerId::SECOND;
    run(map, EditCommand::AddWall { layer, wall });
}

fn add_lighting(map: &mut MapDocument) {
    let layer = LayerId::FOURTH;
    let light = PointLight {
        id: LightId::from_uuid(Uuid::from_u128(30)),
        position: point(2.0, 2.0),
        source: LightSource::DEFAULT,
    };
    let lights = vec![light];
    run(map, EditCommand::AddLights { layer, lights });
    let corners = WorldRect::from_corners(point(0.0, 0.0), point(2.0, 2.0));
    let area = |n: u128, effect| LightArea {
        id: AreaId::from_uuid(Uuid::from_u128(n)),
        geometry: ShapeGeometry::rect(corners).expect("a rectangle"),
        effect,
    };
    let areas = vec![
        area(31, AreaEffect::MagicDarkness),
        area(32, AreaEffect::Light(LightSource::DEFAULT)),
        area(33, AreaEffect::Light(LightSource::DEFAULT)),
    ];
    run(map, EditCommand::AddAreas { layer, areas });
}

#[test]
fn image_only_fields_are_gone_and_the_grid_is_of_lorkarium() {
    let mut map = room_map(10, 6);
    add_notes(&mut map, &["armadilha"]);
    let dark = LightingSettings {
        enabled: true,
        ..LightingSettings::default()
    };
    run(&mut map, EditCommand::SetLighting { settings: dark });
    let html = lorkarium(map, 70.0);
    assert!(button(&html, "Lorkarium").contains("aria-checked=\"true\""));
    assert!(html.contains("No Lorkarium"), "{html}");
    assert!(html.contains(">Mostrar o grid</label>"), "{html}");
    for absent in [
        "Qualidade",
        "Sem perdas",
        "Escuridão e luzes",
        "Imagem do mestre",
        "Na imagem",
    ] {
        assert!(!html.contains(absent), "{absent}: {html}");
    }
}

#[test]
fn the_summary_counts_cells_pixels_walls_openings_and_lights() {
    let mut map = room_map(28, 18);
    add_wall(&mut map);
    let html = lorkarium(map, 100.0);
    let line = "30 × 20 casas · 3.000 × 2.000 px · 3 paredes · 1 porta · 1 janela · 0 luzes";
    assert!(html.contains(line), "{html}");
    assert!(!disabled(&html, "Exportar…"), "{html}");
}

#[test]
fn reduced_resolution_and_left_out_areas_are_warned() {
    let mut map = room_map(32, 20);
    add_lighting(&mut map);
    let html = lorkarium(map, 200.0);
    assert!(
        html.contains(
            "Reduzido para 120 px por célula: o Lorkarium guarda no máximo 4096 px de lado."
        ),
        "{html}"
    );
    assert!(
        html.contains("2 áreas de luz e a escuridão mágica não viram efeito no Lorkarium."),
        "{html}"
    );
    assert!(!disabled(&html, "Exportar…"), "{html}");
}

#[test]
fn a_map_over_100_cells_is_refused_and_blocks() {
    let html = lorkarium(room_map(118, 78), 70.0);
    assert!(
        html.contains(
            "O mapa tem 120 × 80 casas; o Lorkarium aceita até 100 × 100. Marque uma área menor."
        ),
        "{html}"
    );
    assert!(!html.contains("export__size"), "{html}");
    assert!(disabled(&html, "Exportar…"), "{html}");
}

#[test]
fn a_map_with_nothing_drawn_says_so() {
    let name = daidalos_core::document::DocumentName::new("Vazio").expect("a valid name");
    let html = lorkarium(MapDocument::new(name), 70.0);
    assert!(
        html.contains("Não há nada para exportar. Escolha uma camada com desenho."),
        "{html}"
    );
    assert!(disabled(&html, "Exportar…"), "{html}");
}

#[test]
fn an_object_layer_of_lorkarium_offers_tokens_and_other_formats_do_not() {
    let offer = "Objetos: cada objeto vira um token";
    let html = lorkarium(room_map(10, 6), 70.0);
    assert!(html.contains(offer), "{html}");
    assert!(html.contains("0 tokens"), "{html}");
    assert!(html.contains("aria-pressed=\"false\""), "{html}");
    assert!(!render(room_map(10, 6)).contains(offer));
}
