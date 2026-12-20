//! O JSON do `.lkmap`, campo a campo, como o contrato do arquivo pede.

use std::io::{self, BufWriter, Write};

use serde::Serialize;

use super::lights::LightItem;
use super::limits::Contents;
use super::tokens::{TokenFile, TokenItem};
use super::walls::WallItem;
use crate::document::MapDocument;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct LkMap<'a> {
    format: &'static str,
    format_version: u32,
    name: &'a str,
    grid: LkGrid,
    vision: Vision,
    background: LkImage<'a>,
    walls: &'a [WallItem],
    lights: &'a [LightItem],
    token_images: Vec<LkImage<'a>>,
    tokens: &'a [TokenItem],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LkGrid {
    width_cells: u32,
    height_cells: u32,
    visible: bool,
    /// De 0 a 100.
    opacity: u8,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum Vision {
    Dark,
    Daylight,
}

#[derive(Serialize)]
struct LkImage<'a> {
    #[serde(rename = "type")]
    mime: &'static str,
    data: &'a str,
}

impl<'a> LkMap<'a> {
    pub(super) fn of(
        map: &'a MapDocument,
        grid_visible: bool,
        contents: &'a Contents,
        background: &'a str,
    ) -> Self {
        Self {
            format: "lorkarium-map",
            format_version: 1,
            name: map.name().as_str(),
            grid: LkGrid::of(map, contents, grid_visible),
            vision: Vision::of(map),
            background: LkImage::webp(background),
            walls: &contents.walls,
            lights: &contents.lights,
            token_images: Vec::new(),
            tokens: &[],
        }
    }

    pub(super) fn with(mut self, tokens: &'a TokenFile) -> Self {
        self.token_images = tokens
            .images
            .iter()
            .map(|encoded| LkImage::webp(encoded))
            .collect();
        self.tokens = &tokens.items;
        self
    }

    /// Escreve o arquivo em `destination` e esvazia o buffer.
    pub(super) fn write(&self, destination: &mut impl Write) -> io::Result<()> {
        let mut file = BufWriter::new(destination);
        serde_json::to_writer(&mut file, self)?;
        file.flush()
    }
}

impl<'a> LkImage<'a> {
    fn webp(encoded: &'a str) -> Self {
        Self {
            mime: "image/webp",
            data: encoded,
        }
    }
}

impl LkGrid {
    fn of(map: &MapDocument, contents: &Contents, visible: bool) -> Self {
        Self {
            width_cells: contents.area.columns(),
            height_cells: contents.area.rows(),
            visible,
            opacity: percent(map.grid().opacity.get()),
        }
    }
}

impl Vision {
    fn of(map: &MapDocument) -> Self {
        if map.lighting().enabled {
            Self::Dark
        } else {
            Self::Daylight
        }
    }
}

/// A fração em porcento inteiro, sem `as`, que truncaria calado.
fn percent(fraction: f32) -> u8 {
    let value = fraction * 100.0;
    (0..100_u8)
        .find(|&step| value < f32::from(step) + 0.5)
        .unwrap_or(100)
}
