//! A pintura escrita pelo modelo (cor ou textura), comum ao chão e às paredes.

use daidalos_core::document::{
    Color, ContentHash, Paint, Rotation, TextureId, TextureOffset, TextureRef, TextureScale,
};
use daidalos_core::texture::check_texture_image;
use rmcp::schemars::JsonSchema;
use serde::Deserialize;

use crate::mcp::McpPorts;
use crate::mcp::failure::ToolFailure;
use crate::services::TexturePack;

/// Exatamente um de `color` e `texture`.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(deny_unknown_fields)]
pub(in crate::mcp) struct PaintSpec {
    /// "#rrggbb". Give this or `texture`.
    color: Option<String>,
    /// A texture id or hash from `list_catalog` or `import_texture`.
    texture: Option<String>,
    /// Texture only: cells per tile, 0.25 to 8.
    scale: Option<f32>,
    /// Texture only: degrees.
    rotation: Option<f32>,
    /// Texture only: shift in cells, [x, y], -8 to 8.
    offset: Option<[f32; 2]>,
}

impl PaintSpec {
    pub(in crate::mcp) fn resolve(&self, ports: &McpPorts) -> Result<Paint, ToolFailure> {
        match (&self.color, &self.texture) {
            (Some(color), None) if !self.has_transform() => solid(color),
            (None, Some(texture)) => self.textured(texture, ports),
            _ => Err(ToolFailure::invalid(
                "paint",
                self,
                &"expected exactly one of color and texture; scale, rotation and offset only \
                  with texture",
            )),
        }
    }

    const fn has_transform(&self) -> bool {
        self.scale.is_some() || self.rotation.is_some() || self.offset.is_some()
    }

    fn textured(&self, id: &str, ports: &McpPorts) -> Result<Paint, ToolFailure> {
        let (texture, fallback) = found(id, ports)?;
        let scale = self.scale.map(TextureScale::new).transpose();
        let scale = scale.map_err(|error| ToolFailure::invalid("scale", &self.scale, &error))?;
        let rotation = self.rotation.map(Rotation::new).transpose();
        let rotation =
            rotation.map_err(|error| ToolFailure::invalid("rotation", &self.rotation, &error))?;
        let offset = self.offset.map(TextureOffset::try_from).transpose();
        let offset =
            offset.map_err(|error| ToolFailure::invalid("offset", &self.offset, &error))?;
        Ok(Paint::Texture {
            texture,
            scale: scale.unwrap_or(TextureScale::DEFAULT),
            fallback,
            rotation: rotation.unwrap_or_default(),
            offset: offset.unwrap_or_default(),
        })
    }
}

fn solid(text: &str) -> Result<Paint, ToolFailure> {
    Color::from_hex(text)
        .map(Paint::Solid)
        .map_err(|error| ToolFailure::invalid("color", &text, &error))
}

fn unknown(id: &str) -> ToolFailure {
    let reason = "not found, expected a texture id or hash from list_catalog or import_texture";
    ToolFailure::invalid("texture", &id, &reason)
}

/// A textura do pacote ou do cache local, com a cor de reserva que o app usaria.
fn found(id: &str, ports: &McpPorts) -> Result<(TextureRef, Color), ToolFailure> {
    if let Some(pack) = TexturePack::find(id) {
        let id = TextureId::new(pack.id).map_err(|_| unknown(id))?;
        return Ok((TextureRef::Builtin { id }, pack.fallback));
    }
    let hash = ContentHash::from_hex(id).map_err(|_| unknown(id))?;
    let bytes = ports.stores.textures.load(&hash);
    let bytes = bytes.map_err(|error| ToolFailure::new(error.to_string()))?;
    let bytes = bytes.ok_or_else(|| unknown(id))?;
    let image = check_texture_image(&bytes)
        .map_err(|error| ToolFailure::invalid("texture", &id, &error))?;
    Ok((TextureRef::Upload { hash }, image.average))
}
