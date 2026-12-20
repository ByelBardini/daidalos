//! O caminho único de edição do mapa (ler, aplicar comandos, gravar) e o desfazer.

use std::collections::HashMap;
use std::sync::Arc;

use daidalos_api::library::MapId;
use daidalos_api::maps::{MapResponse, SaveMapDocumentRequest};
use daidalos_core::commands::{CommandError, EditCommand, History};
use daidalos_core::document::{Layer, LayerId, MapDocument};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::schemars::JsonSchema;
use rmcp::{tool, tool_router};
use serde::Deserialize;
use serde_json::json;
use tokio::sync::Mutex;
use uuid::Uuid;

use super::McpPorts;
use super::failure::ToolFailure;
use super::reply;
use super::server::DaidalosServer;
use crate::services::LibraryFailure;

/// Quantas vezes uma edição é reaplicada quando o mapa muda entre ler e gravar.
const ATTEMPTS: usize = 3;

/// O histórico de um mapa e a versão que a última gravação desta execução deixou.
struct Session {
    history: History,
    doc_version: u64,
}

/// O que uma edição deixou no banco.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Edited {
    pub(super) doc_version: u64,
    /// `false` quando não havia comando: nada foi gravado.
    pub(super) changed: bool,
}

/// O histórico de edição de cada mapa nesta execução do servidor.
pub(super) struct EditSessions {
    ports: Arc<McpPorts>,
    // O lock atravessa o ler → gravar: duas chamadas não se sobrescrevem.
    sessions: Mutex<HashMap<MapId, Session>>,
}

impl EditSessions {
    pub(super) fn new(ports: Arc<McpPorts>) -> Self {
        Self {
            ports,
            sessions: Mutex::default(),
        }
    }

    /// Lê o mapa, pede os comandos a `build`, aplica-os como um passo só e
    /// grava. Se o mapa mudar no meio, relê e chama `build` de novo (até 3
    /// vezes), com o histórico zerado.
    pub(super) async fn edit<F>(&self, map_id: &MapId, mut build: F) -> Result<Edited, ToolFailure>
    where
        F: FnMut(&MapDocument) -> Result<Vec<EditCommand>, ToolFailure> + Send,
    {
        let mut sessions = self.sessions.lock().await;
        for _ in 0..ATTEMPTS {
            let map = self.read(map_id).await?;
            let version = map.summary.doc_version;
            let commands = build(&map.document)?;
            if commands.is_empty() {
                return Ok(Edited {
                    doc_version: version,
                    changed: false,
                });
            }
            let mut history = history_at(&sessions, map_id, version);
            let mut document = map.document.clone();
            history
                .execute(&mut document, EditCommand::Batch(commands))
                .map_err(|error| refusal(error, &map.document))?;
            if let Some(doc_version) = self.save(map_id, version, document).await? {
                sessions.insert(
                    map_id.clone(),
                    Session {
                        history,
                        doc_version,
                    },
                );
                return Ok(Edited {
                    doc_version,
                    changed: true,
                });
            }
            sessions.remove(map_id);
        }
        Err(ToolFailure::new(format!(
            "map_id {:?}: the map kept changing elsewhere ({ATTEMPTS} attempts), expected it to \
             hold still long enough to save; call the tool again",
            map_id.as_str()
        )))
    }

    /// Desfaz a última chamada de edição desta execução e grava; `None` quando
    /// não há o que desfazer (inclusive se o mapa mudou por fora).
    pub(super) async fn undo(&self, map_id: &MapId) -> Result<Option<u64>, ToolFailure> {
        let mut sessions = self.sessions.lock().await;
        let map = self.read(map_id).await?;
        let version = map.summary.doc_version;
        let mut history = history_at(&sessions, map_id, version);
        let mut document = map.document.clone();
        let undone = history
            .undo(&mut document)
            .map_err(|error| refusal(error, &map.document))?;
        if !undone {
            sessions.remove(map_id);
            return Ok(None);
        }
        let Some(doc_version) = self.save(map_id, version, document).await? else {
            sessions.remove(map_id);
            return Ok(None);
        };
        let session = Session {
            history,
            doc_version,
        };
        sessions.insert(map_id.clone(), session);
        Ok(Some(doc_version))
    }

    async fn read(&self, map_id: &MapId) -> Result<MapResponse, ToolFailure> {
        let read = self.ports.library.get_map(map_id).await;
        read.map_err(|failure| ToolFailure::library(failure, &subject(map_id)))
    }

    /// A versão nova, ou `None` se a lida já não é a do banco.
    async fn save(
        &self,
        map_id: &MapId,
        doc_version: u64,
        document: MapDocument,
    ) -> Result<Option<u64>, ToolFailure> {
        let request = SaveMapDocumentRequest::new(doc_version, document);
        match self.ports.library.save_map_document(map_id, &request).await {
            Ok(summary) => Ok(Some(summary.doc_version)),
            Err(LibraryFailure::VersionConflict) => Ok(None),
            Err(failure) => Err(ToolFailure::library(failure, &subject(map_id))),
        }
    }
}

fn subject(map_id: &MapId) -> String {
    format!("map_id {:?}", map_id.as_str())
}

/// O histórico guardado, se ainda é o da versão do banco; senão, um vazio.
fn history_at(sessions: &HashMap<MapId, Session>, map_id: &MapId, doc_version: u64) -> History {
    sessions
        .get(map_id)
        .filter(|session| session.doc_version == doc_version)
        .map(|session| session.history.clone())
        .unwrap_or_default()
}

/// A recusa do core; a de camada travada diz o nome e como destravar.
fn refusal(error: CommandError, document: &MapDocument) -> ToolFailure {
    let locked = match error {
        CommandError::LayerLocked { id } => document.layer(id),
        _ => None,
    };
    locked.map_or_else(|| ToolFailure::new(error.to_string()), locked_layer)
}

/// A recusa de editar uma camada travada.
pub(super) fn locked_layer(layer: &Layer) -> ToolFailure {
    ToolFailure::new(format!(
        "layer {:?} ({}) is locked, expected an unlocked layer; unlock it with edit_layers \
         set_locked",
        layer.name().as_str(),
        layer.id()
    ))
}

/// O uuid de um id escrito pelo modelo.
pub(super) fn parse_id(field: &str, text: &str) -> Result<Uuid, ToolFailure> {
    Uuid::parse_str(text).map_err(|_| {
        ToolFailure::invalid(
            field,
            &text,
            &"expected an id (uuid) as returned by get_map",
        )
    })
}

/// O id de camada escrito pelo modelo.
pub(super) fn layer_id(text: &str) -> Result<LayerId, ToolFailure> {
    parse_id("layer_id", text).map(LayerId::from_uuid)
}

/// Os comandos de uma chamada, aplicados a uma cópia enquanto são montados: cada
/// operação enxerga o que as anteriores fizeram, e a recusa sai na hora.
pub(super) struct Draft {
    document: MapDocument,
    commands: Vec<EditCommand>,
}

impl Draft {
    pub(super) fn new(document: &MapDocument) -> Self {
        Self {
            document: document.clone(),
            commands: Vec::new(),
        }
    }

    /// O mapa como fica com os comandos já aceitos.
    pub(super) const fn document(&self) -> &MapDocument {
        &self.document
    }

    pub(super) fn apply(&mut self, command: EditCommand) -> Result<(), ToolFailure> {
        let applied = command.clone().apply(&mut self.document);
        applied.map_err(|error| refusal(error, &self.document))?;
        self.commands.push(command);
        Ok(())
    }

    /// Os comandos de uma lista de operações; a recusa leva o índice dela.
    pub(super) fn of_operations<T>(
        document: &MapDocument,
        operations: &[T],
        mut step: impl FnMut(&mut Self, &T) -> Result<(), ToolFailure>,
    ) -> Result<Vec<EditCommand>, ToolFailure> {
        let mut draft = Self::new(document);
        for (index, operation) in operations.iter().enumerate() {
            step(&mut draft, operation).map_err(|failure| failure.at_operation(index))?;
        }
        Ok(draft.commands)
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub(super) struct UndoEdit {
    /// The map to undo on.
    map_id: String,
}

#[tool_router(router = edit_session_router, vis = "pub(super)")]
impl DaidalosServer {
    #[tool(
        description = "Undo your last editing call on a map (the whole call, one step at a time). \
                       Only edits made by this server session; if the map was changed elsewhere \
                       since, there is nothing to undo."
    )]
    pub(super) async fn undo_edit(
        &self,
        Parameters(ask): Parameters<UndoEdit>,
    ) -> Result<String, ToolFailure> {
        let undone = self.sessions.undo(&MapId::new(ask.map_id)).await?;
        let answer = undone.map_or_else(
            || json!({ "undone": false, "reason": "nothing to undo" }),
            |doc_version| json!({ "undone": true, "doc_version": doc_version }),
        );
        reply::json(&answer)
    }
}

#[cfg(test)]
mod tests;
