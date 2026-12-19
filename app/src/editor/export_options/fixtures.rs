//! Mapas dos testes do modelo e do diálogo.

use std::any::Any;
use std::rc::Rc;

use dioxus::core::ElementId;
use dioxus::html::{
    PlatformEventData, SerializedFormData, SerializedHtmlEventConverter, set_event_converter,
};
use dioxus::prelude::{Event, VirtualDom};

use daidalos_core::commands::{EditCommand, History};
use daidalos_core::document::{
    AreaFill, Color, DocumentName, LayerId, MapDocument, Note, NoteIcon, NoteId, NoteText, Paint,
    ShapeId,
};
use daidalos_core::geometry::{ShapeGeometry, WorldPoint, WorldRect};
use uuid::Uuid;

/// Marca uma caixa: o `change` que o `dom_events` da biblioteca não tem.
pub(crate) fn check_box(dom: &VirtualDom, target: ElementId) {
    set_event_converter(Box::new(SerializedHtmlEventConverter));
    let data = SerializedFormData::new("true".to_owned(), Vec::new());
    let data: Rc<dyn Any> = Rc::new(PlatformEventData::new(Box::new(data)));
    let event = Event::new(data, true);
    dom.runtime().handle_event("change", event, target);
}

/// Aplica o comando pelo histórico, como o editor.
pub(crate) fn run(map: &mut MapDocument, command: EditCommand) {
    History::default()
        .execute(map, command)
        .expect("the command applies");
}

/// Um mapa com uma sala de `columns` × `rows` células na origem; com a
/// borda, o conteúdo tem 2 células a mais em cada lado.
pub(crate) fn room_map(columns: u16, rows: u16) -> MapDocument {
    let mut map = MapDocument::new(DocumentName::new("Cripta").expect("a valid name"));
    let corner = |x, y| WorldPoint::new(x, y).expect("inside the world");
    let rect = WorldRect::from_corners(
        corner(0.0, 0.0),
        corner(f32::from(columns), f32::from(rows)),
    );
    let shape = AreaFill::new(
        ShapeId::from_uuid(Uuid::from_u128(1)),
        ShapeGeometry::rect(rect).expect("a rectangle with area"),
        Some(Paint::Solid(Color::rgb(0, 0, 0))),
        None,
    );
    let layer = LayerId::FIRST;
    run(&mut map, EditCommand::AddShape { layer, shape });
    map
}

/// O mesmo mapa com o grid oculto, como o documento salvo o traria.
pub(crate) fn hide_grid(map: &MapDocument) -> MapDocument {
    let mut saved = serde_json::to_value(map).expect("a map serializes");
    saved["grid"]["visible"] = false.into();
    serde_json::from_value(saved).expect("a saved map loads")
}

/// Põe uma nota com cada texto na camada de Notas do mapa novo.
pub(crate) fn add_notes(map: &mut MapDocument, texts: &[&str]) {
    let notes = (1u16..).zip(texts).map(|(index, text)| Note {
        id: NoteId::from_uuid(Uuid::from_u128(u128::from(index) + 100)),
        position: WorldPoint::new(f32::from(index), 1.0).expect("inside the world"),
        text: NoteText::new(text).expect("a short text"),
        icon: NoteIcon::default(),
        color: Color::rgb(216, 178, 90),
    });
    let notes = notes.collect();
    let layer = LayerId::FIFTH;
    run(map, EditCommand::AddNotes { layer, notes });
}
