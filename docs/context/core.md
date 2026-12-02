# core (`daidalos-core`)

Rust puro com as regras que o app **e** o servidor usam. Hoje tem só os valores do grid e do mundo; `MapDocument`, comandos, render e exportação ainda não existem (alvo na spec §4, §6, §7).

## Regras do crate

- Sem relógio, sem I/O, sem rede, sem ambiente, sem runtime assíncrono, sem sorteio global: tempo, ids e sementes chegam por parâmetro. O `crates/core/clippy.toml` proíbe `SystemTime`, `Instant`, `std::env`, `std::fs` e `std::net` (`disallowed-methods`/`disallowed-types`).
- Valores imutáveis: campo privado, construtor que recusa citando o valor e a faixa (`thiserror`), getter `get()`/`x()`/`y()`. Exceção: `GridSettings` tem campos públicos porque cada campo já é válido pelo próprio tipo.
- Serde nos valores que vão para o documento: o tipo validado desserializa por `#[serde(try_from = …, into = …)]`, então JSON inválido falha ao ler, nunca cria valor fora da faixa. Structs do documento usam `#[serde(deny_unknown_fields)]`.
- Sem `as` que trunque. Float → inteiro (que a std não tem por `TryFrom`) só depois de conferir a faixa, com `#[expect(clippy::as_conversions, clippy::cast_possible_truncation, reason = …)]` na linha (`geometry/world.rs::floor_to_i32`).
- Dependências: `serde`, `thiserror`; `serde_json` só em `[dev-dependencies]` (testes de serde).

## Módulos

| Módulo | Arquivo | Tipos públicos |
| ------ | ------- | -------------- |
| `document` | `src/document/color.rs` | `Color` (RGB 8 bits; `rgb`, `from_hex`, `to_hex`, `red`/`green`/`blue`), `ColorError::InvalidHex { text }` |
| `document` | `src/document/grid.rs` | `Opacity`, `GridThickness`, `GridError`, `GridLineStyle { Line, Dotted }`, `GridSettings`, `MAP_BACKGROUND_DEFAULT` |
| `geometry` | `src/geometry/world.rs` | `WorldPoint`, `CellCoord`, `WorldError` |
| `geometry` | `src/geometry/pixels_per_cell.rs` | `PixelsPerCell`, `PixelsPerCellError` |

Os submódulos são privados; tudo sai por `pub use` em `document/mod.rs` e `geometry/mod.rs` (`daidalos_core::document::Color`, `daidalos_core::geometry::PixelsPerCell`).

## Valores e faixas

| Valor | Faixa | Recusa (mensagem) | Serde |
| ----- | ----- | ----------------- | ----- |
| `Color` | `#rrggbb`, maiúscula ou minúscula; escreve minúsculo | `color must be #rrggbb (6 hex digits after '#'), got "<texto>"` | texto `"#d9cfb8"` |
| `Opacity` | `0.0..=1.0` | `opacity must be 0.0..=1.0, got <v>` (`NaN` recusado) | número |
| `GridThickness` | `(0.0, 0.5]` célula | `grid thickness must be (0.0, 0.5] cells, got <v>` | número |
| `GridLineStyle` | `Line` (padrão), `Dotted` | — | `"line"`, `"dotted"` |
| `WorldPoint` | `x`, `y` finitos, em células | `world point must have finite coordinates, got (<x>, <y>)` | — (ainda não) |
| `CellCoord` | `i32` por eixo, negativos incluídos | `CellCoord::containing` fora de `i32`: `world point must lie within i32 cell range, got (<x>, <y>)` | — (ainda não) |
| `PixelsPerCell` | `10..=400`; `MIN` 10, `MAX` 400, `DEFAULT` 70 (= 100 %) | `pixels per cell must be 10..=400, got <v>` | — (não vai para o documento) |

- `CellCoord::containing(point)` arredonda para baixo: `(-0.5, 2.99)` → `(-1, 2)`.
- `PixelsPerCell::clamped(v)` traz qualquer valor para a faixa (zoom da roda passando do limite); `NaN` vira `MIN`.

## Padrões

- `GridSettings::default()`: cor `#000000`, opacidade 0,25, espessura 0,02 célula, `GridLineStyle::Line`, visível. JSON: `{"color":"#000000","opacity":0.25,"thickness":0.02,"style":"line","visible":true}`.
- `MAP_BACKGROUND_DEFAULT`: pergaminho `#d9cfb8` (o mapa claro dentro da moldura escura).

## Testes

- Unit no `mod tests` de cada arquivo; doctest em cada item público. `cargo test -p daidalos-core`.

## Armadilhas

- `i32::MAX` não cabe exato em `f32` (vira 2³¹): o limite superior de `floor_to_i32` é exclusivo (`< 2_147_483_648.0`).
- `f32::clamp` devolve `NaN` para `NaN`: por isso `PixelsPerCell::clamped` trata `NaN` antes.
