//! O "Salvar como" enquanto o usuário não responde.

use std::sync::atomic::AtomicUsize;

use super::*;
use crate::services::SaveAnswer;

/// Um diálogo que fica aberto; conta quantas vezes abriram.
#[derive(Default)]
struct OpenDialog {
    asked: AtomicUsize,
}

impl SavePicker for OpenDialog {
    fn pick(&self, _: &str, _: SaveKind) -> SaveAnswer {
        self.asked.fetch_add(1, Ordering::SeqCst);
        Box::pin(std::future::pending())
    }
}

#[test]
fn a_second_request_while_the_save_dialog_is_open_asks_nothing() {
    let (mut fixture, _) = saving_to_memory(0);
    let picker = Arc::new(OpenDialog::default());
    fixture.driver.ports.picker = picker.clone();
    let map = room("Cripta", 2.0);
    let mut context = Context::from_waker(Waker::noop());

    let mut first = pin!(fixture.driver.start_lorkarium(&map, options(), "Cripta"));
    assert!(first.as_mut().poll(&mut context).is_pending());
    answered(fixture.driver.start(&map, options(), "Cripta"));

    assert_eq!(picker.asked.load(Ordering::SeqCst), 1);
    assert_eq!(fixture.status(), ExportStatus::Idle);
}
