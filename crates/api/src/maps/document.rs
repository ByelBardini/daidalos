//! `PUT /maps/{id}/document`: o autosave do editor manda o documento inteiro
//! com a versão que viu; a resposta é o `MapSummary` com a versão nova.

use daidalos_core::document::MapDocument;
use serde::{Deserialize, Serialize};

/// O teto do corpo do `PUT /maps/{id}/document`: acima dele o server responde
/// `413` com `DOCUMENT_TOO_LARGE`.
///
/// # Examples
///
/// ```
/// use daidalos_api::maps::MAX_MAP_DOCUMENT_BYTES;
///
/// assert_eq!(MAX_MAP_DOCUMENT_BYTES, 8 * 1024 * 1024);
/// ```
pub const MAX_MAP_DOCUMENT_BYTES: usize = 8 * 1024 * 1024;

/// Corpo do `PUT /maps/{id}/document`: a versão que o app viu (versão velha
/// responde `409`) e o documento, que o core já valida ao ler.
///
/// # Examples
///
/// ```
/// use daidalos_api::maps::SaveMapDocumentRequest;
/// use daidalos_core::document::{DocumentName, MapDocument};
///
/// let document = MapDocument::new(DocumentName::new("Taverna")?);
/// let request = SaveMapDocumentRequest::new(4, document);
/// assert_eq!(request.doc_version, 4);
/// # Ok::<(), daidalos_core::document::DocumentNameError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaveMapDocumentRequest {
    /// A versão do documento que o app tem.
    pub doc_version: u64,
    /// O documento inteiro.
    pub document: MapDocument,
}

impl SaveMapDocumentRequest {
    /// Junta a versão vista e o documento a salvar.
    ///
    /// # Examples
    ///
    /// ```
    /// use daidalos_api::maps::SaveMapDocumentRequest;
    /// use daidalos_core::document::{DocumentName, MapDocument};
    ///
    /// let document = MapDocument::new(DocumentName::new("Cripta")?);
    /// let request = SaveMapDocumentRequest::new(1, document.clone());
    /// assert_eq!(request.document, document);
    /// # Ok::<(), daidalos_core::document::DocumentNameError>(())
    /// ```
    #[must_use]
    pub const fn new(doc_version: u64, document: MapDocument) -> Self {
        Self {
            doc_version,
            document,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FLOOR_SHAPES: &str = r#"{"kind":"floor","shapes":[]}"#;
    const TWO_POINT_POLYGON: &str = r##"{"kind":"floor","shapes":[{"id":"00000000-0000-7000-8000-0000000000aa","geometry":{"kind":"polygon","points":[[1.0,1.0],[4.0,1.0]]},"fill":{"kind":"color","color":"#8a8273"},"stroke":null}]}"##;

    fn document_with(content: &str) -> String {
        format!(
            r##"{{"schema_version":7,"name":"Cripta do Rei Afogado","grid":{{"color":"#000000","opacity":0.25,"thickness":0.02,"style":"line","visible":true}},"background":"#d9cfb8","layers":[{{"id":"00000000-0000-7000-8000-000000000001","name":"Chão","visible":true,"locked":false,"opacity":1.0,"content":{content}}}]}}"##
        )
    }

    fn request_json(extra: &str, content: &str) -> String {
        format!(
            r#"{{"doc_version":3,"document":{}{extra}}}"#,
            document_with(content)
        )
    }

    #[test]
    fn request_reads_the_version_and_the_validated_document() {
        let json = request_json("", FLOOR_SHAPES);
        let request: SaveMapDocumentRequest = serde_json::from_str(&json).unwrap();
        assert_eq!(request.doc_version, 3);
        let names: Vec<&str> = request
            .document
            .layers()
            .iter()
            .map(|layer| layer.name().as_str())
            .collect();
        assert_eq!(names, ["Chão"]);
    }

    #[test]
    fn request_refuses_an_unknown_field() {
        let json = request_json(r#","force":true"#, FLOOR_SHAPES);
        let message = serde_json::from_str::<SaveMapDocumentRequest>(&json)
            .unwrap_err()
            .to_string();
        assert!(message.contains("unknown field `force`"), "{message}");
    }

    #[test]
    fn request_refuses_a_polygon_with_two_points() {
        let json = request_json("", TWO_POINT_POLYGON);
        let message = serde_json::from_str::<SaveMapDocumentRequest>(&json)
            .unwrap_err()
            .to_string();
        assert!(message.contains("polygon must have >= 3"), "{message}");
    }

    #[test]
    fn request_round_trips_through_json() {
        let request: SaveMapDocumentRequest =
            serde_json::from_str(&request_json("", FLOOR_SHAPES)).unwrap();
        let json = serde_json::to_string(&request).unwrap();
        assert_eq!(
            serde_json::from_str::<SaveMapDocumentRequest>(&json).unwrap(),
            request
        );
    }

    fn textured_shape(fill: &str) -> String {
        format!(
            r#"{{"kind":"floor","shapes":[{{"id":"00000000-0000-7000-8000-0000000000aa","geometry":{{"kind":"rect","min":[1.0,1.0],"max":[9.0,7.0]}},"fill":{fill},"stroke":null}}]}}"#
        )
    }

    fn error_of(fill: &str) -> String {
        let json = request_json("", &textured_shape(fill));
        serde_json::from_str::<SaveMapDocumentRequest>(&json)
            .unwrap_err()
            .to_string()
    }

    #[test]
    fn request_refuses_a_texture_scale_out_of_range() {
        let fill = r##"{"kind":"texture","texture":{"kind":"builtin","id":"pedra-lisa"},"scale":99,"fallback":"#8a8273"}"##;
        // O `FillInput` untagged do core engole a mensagem da faixa; a recusa é o que vale aqui.
        let _refusal = error_of(fill);
    }

    #[test]
    fn request_refuses_an_upload_hash_with_ten_digits() {
        let fill = r##"{"kind":"texture","texture":{"kind":"upload","hash":"0123456789"},"scale":2.0,"fallback":"#8a8273"}"##;
        let _refusal = error_of(fill);
    }

    #[test]
    fn request_accepts_a_builtin_texture_fill_and_round_trips_it() {
        let fill = r##"{"kind":"texture","texture":{"kind":"builtin","id":"pedra-lisa"},"scale":2.0,"fallback":"#8a8273"}"##;
        let json = request_json("", &textured_shape(fill));
        let request: SaveMapDocumentRequest = serde_json::from_str(&json).unwrap();
        let again = serde_json::to_string(&request).unwrap();
        assert!(again.contains(fill), "{again}");
    }

    const WALLS_LAYER: &str = r##"{"kind":"walls","walls":[{"id":"00000000-0000-7000-8000-0000000000d1","points":[[2.0,2.0],[4.0,2.0]],"closed":false,"thickness":0.2,"paint":{"kind":"color","color":"#5b564d"},"openings":[{"id":"00000000-0000-7000-8000-0000000000e1","kind":"door","segment":0,"center":0.5,"width":WIDTH}]}]}"##;

    fn walls_error(width: &str) -> String {
        let json = request_json("", &WALLS_LAYER.replace("WIDTH", width));
        serde_json::from_str::<SaveMapDocumentRequest>(&json)
            .unwrap_err()
            .to_string()
    }

    #[test]
    fn request_refuses_an_opening_wider_than_its_segment_citing_the_numbers() {
        let message = walls_error("3.0");
        assert!(
            message.contains("opening does not fit: segment 0 is 2 cells long, opening needs 3"),
            "{message}"
        );
    }

    #[test]
    fn request_accepts_a_wall_with_a_door_that_fits() {
        let json = request_json("", &WALLS_LAYER.replace("WIDTH", "1.0"));
        assert!(serde_json::from_str::<SaveMapDocumentRequest>(&json).is_ok());
    }

    #[test]
    fn request_refuses_an_object_scale_of_11_citing_the_value() {
        let content = r#"{"kind":"objects","objects":[{"id":"00000000-0000-7000-8000-0000000000f1","asset":{"kind":"builtin","id":"barril"},"position":[4.0,4.0],"size":{"width":1.0,"height":1.0},"rotation":0.0,"scale":11.0,"flip_x":false,"flip_y":false}]}"#;
        let message = serde_json::from_str::<SaveMapDocumentRequest>(&request_json("", content))
            .unwrap_err()
            .to_string();
        assert!(message.contains("got 11"), "{message}");
    }

    #[test]
    fn request_refuses_a_light_radius_of_41_citing_the_value() {
        let content = r##"{"kind":"lighting","lights":[{"id":"00000000-0000-7000-8000-0000000000e1","position":[1.0,1.0],"source":{"color":"#ffd9a0","intensity":0.9,"radius":41.0,"softness":0.5}}],"areas":[]}"##;
        let message = serde_json::from_str::<SaveMapDocumentRequest>(&request_json("", content))
            .unwrap_err()
            .to_string();
        assert!(message.contains("got 41"), "{message}");
    }
}
