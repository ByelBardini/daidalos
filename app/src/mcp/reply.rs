//! A resposta de texto das ferramentas: o valor em JSON.

use serde::Serialize;

use super::failure::ToolFailure;

/// O JSON compacto de `value`.
pub(crate) fn json(value: &impl Serialize) -> Result<String, ToolFailure> {
    serde_json::to_string(value)
        .map_err(|error| ToolFailure::new(format!("reply could not be written as JSON: {error}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reply_is_compact_json() {
        assert_eq!(json(&[1, 2]).unwrap(), "[1,2]");
    }
}
