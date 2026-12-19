//! O `Batch`: vários comandos como um passo só, atômico.

use super::{CommandError, EditCommand};
use crate::document::MapDocument;

pub(super) fn apply_batch(
    document: &mut MapDocument,
    commands: Vec<EditCommand>,
) -> Result<EditCommand, CommandError> {
    let mut inverses = Vec::with_capacity(commands.len());
    for command in commands {
        match command.apply(document) {
            Ok(inverse) => inverses.push(inverse),
            Err(refused) => {
                roll_back(document, inverses);
                return Err(refused);
            }
        }
    }
    inverses.reverse();
    Ok(EditCommand::Batch(inverses))
}

#[expect(
    clippy::expect_used,
    reason = "o inverso de um comando que acabou de ser aplicado vale no documento que ele deixou"
)]
fn roll_back(document: &mut MapDocument, inverses: Vec<EditCommand>) {
    for inverse in inverses.into_iter().rev() {
        inverse
            .apply(document)
            .expect("the inverse of a command just applied always applies");
    }
}
