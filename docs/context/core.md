# core (`daidalos-core`)

Rust puro com as regras que o app **e** o servidor usam. Hoje tem os valores do grid e do mundo e o `MapDocument` schema 1 (nome, grid e fundo, sem camadas) com a migração, e as regras da biblioteca (nomes de pasta e tag, limites, árvore de pastas, nome da cópia); comandos, render e exportação ainda não existem (alvo na spec §4, §6, §7).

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
| `document` | `src/document/map_document.rs` | `MapDocument` (`new`, `rename`, getters `schema_version`/`name`/`grid`/`background`), `DocumentName` (`new`, `as_str`, `MAX_CHARS`), `DocumentNameError::Length { length }`, `SchemaVersion` (`CURRENT`, `get`) |
| `document` | `src/document/migration.rs` | `MigrationError::{FromTheFuture, Unknown} { found }`; privados: `RawMapDocument` (o documento como gravado) e `upgrade` |
| `document` | `src/document/grid.rs` | `Opacity`, `GridThickness`, `GridError`, `GridLineStyle { Line, Dotted }`, `GridSettings`, `MAP_BACKGROUND_DEFAULT` |
| `geometry` | `src/geometry/world.rs` | `WorldPoint`, `CellCoord`, `WorldError` |
| `geometry` | `src/geometry/pixels_per_cell.rs` | `PixelsPerCell`, `PixelsPerCellError` |
| `library` | `src/library/names.rs` | `MapName`/`MapNameError` (reexport de `DocumentName`/`DocumentNameError`), `FolderName`, `FolderNameError::Length { length }`, `TagName` (`folded`), `TagNameError::Length { length }`, `MAX_TAGS_PER_MAP` (20), `MAX_FOLDER_DEPTH` (16), `copy_name` |
| `library` | `src/library/folder_tree.rs` | `FolderTree<Id>` (`new`, `depth`, `subtree_height`, `descendants`, `check_move`, `check_create`), `FolderTreeError<Id>::{MissingParent, Cycle}`, `FolderMoveError<Id>::{IntoItself, TooDeep, UnknownFolder}` |

Os submódulos são privados; tudo sai por `pub use` em `document/mod.rs`, `geometry/mod.rs` e `library/mod.rs` (`daidalos_core::document::Color`, `daidalos_core::geometry::PixelsPerCell`).

## Valores e faixas

| Valor | Faixa | Recusa (mensagem) | Serde |
| ----- | ----- | ----------------- | ----- |
| `Color` | `#rrggbb`, maiúscula ou minúscula; escreve minúsculo | `color must be #rrggbb (6 hex digits after '#'), got "<texto>"` | texto `"#d9cfb8"` |
| `Opacity` | `0.0..=1.0` | `opacity must be 0.0..=1.0, got <v>` (`NaN` recusado) | número |
| `GridThickness` | `(0.0, 0.5]` célula | `grid thickness must be (0.0, 0.5] cells, got <v>` | número |
| `DocumentName` | 1..=120 `char` depois do trim das pontas | `map name must have 1..=120 characters after trimming, got <n>` | texto |
| `FolderName` | 1..=80 `char` depois do trim das pontas | `folder name must have 1..=80 characters after trimming, got <n>` | texto |
| `TagName` | 1..=40 `char` depois do trim; `folded()` (minúsculas) é a chave da unicidade, igual ao índice `lower(name)` do Postgres | `tag name must have 1..=40 characters after trimming, got <n>` | texto |
| Tags por mapa | `MAX_TAGS_PER_MAP` = 20 | (quem aplica: api/server) | — |
| Profundidade de pasta | `MAX_FOLDER_DEPTH` = 16 níveis (filha da raiz = 1) | `folder depth must be <= 16, got <depth>` (`FolderMoveError::TooDeep`) | — |
| `SchemaVersion` | `1..=CURRENT` (hoje 1) na leitura | `map document schema_version must be <= 1, got <v>` (futura) · `… must be 1..=1, got 0` | número; escreve sempre `CURRENT` |
| `GridLineStyle` | `Line` (padrão), `Dotted` | — | `"line"`, `"dotted"` |
| `WorldPoint` | `x`, `y` finitos, em células | `world point must have finite coordinates, got (<x>, <y>)` | — (ainda não) |
| `CellCoord` | `i32` por eixo, negativos incluídos | `CellCoord::containing` fora de `i32`: `world point must lie within i32 cell range, got (<x>, <y>)` | — (ainda não) |
| `PixelsPerCell` | `10..=400`; `MIN` 10, `MAX` 400, `DEFAULT` 70 (= 100 %) | `pixels per cell must be 10..=400, got <v>` | — (não vai para o documento) |

- `CellCoord::containing(point)` arredonda para baixo: `(-0.5, 2.99)` → `(-1, 2)`.
- `PixelsPerCell::clamped(v)` traz qualquer valor para a faixa (zoom da roda passando do limite); `NaN` vira `MIN`.

## Padrões

- `GridSettings::default()`: cor `#000000`, opacidade 0,25, espessura 0,02 célula, `GridLineStyle::Line`, visível. JSON: `{"color":"#000000","opacity":0.25,"thickness":0.02,"style":"line","visible":true}`.
- `MAP_BACKGROUND_DEFAULT`: pergaminho `#d9cfb8` (o mapa claro dentro da moldura escura).

## Documento do mapa

- `MapDocument::new(name)` nasce com `SchemaVersion::CURRENT`, `GridSettings::default()` e `MAP_BACKGROUND_DEFAULT`; `rename` troca só o nome. Campos privados, `deny_unknown_fields` (`"layers"` é recusado no schema 1).
- Leitura por um caminho só: `#[serde(try_from = "RawMapDocument")]` → `upgrade` aplica os passos até `CURRENT` (hoje nenhum) → `MapDocument`. Escrita direta, com o `schema_version` atual.
- **Mudou a forma do documento** (campo novo, camadas): sobe `SchemaVersion::CURRENT`, o `RawMapDocument` passa a aceitar as versões antigas e `upgrade` ganha o passo. Arquivo antigo continua abrindo.
- JSON de referência (testes do core e do server): `{"schema_version":1,"name":"Cripta do Rei Afogado","grid":{"color":"#000000","opacity":0.25,"thickness":0.02,"style":"line","visible":true},"background":"#d9cfb8"}`.

## Biblioteca

- `copy_name(&MapName) -> MapName`: `"<original> (cópia)"`; passaria de 120 `char` → corta o original para 112 e tira o espaço do fim antes do sufixo. Nunca falha.
- `FolderTree<Id: Copy + Eq + Hash + Debug>` nasce de `(id, pai)` com a raiz como `None` e recusa pai ausente e ciclo. `depth`: filha da raiz = 1; `subtree_height`: a pasta sozinha = 1; id fora da árvore conta 0 nos dois. `descendants` sai em qualquer ordem.
- `check_move(folder, target)`: `UnknownFolder` (pasta ou destino fora da árvore) → `IntoItself` (destino é ela ou descendente) → `TooDeep` quando `depth(target) + subtree_height(folder) > 16`. `check_create(parent)` é a mesma conta com altura 1.
- Quem usa: o diálogo "Mover para…" e o arrastar do app (desabilitam o destino recusado) e o domínio de `folders` no server (recusa).

## Testes

- Unit no `mod tests` de cada arquivo; doctest em cada item público. `cargo test -p daidalos-core`.

## Armadilhas

- `i32::MAX` não cabe exato em `f32` (vira 2³¹): o limite superior de `floor_to_i32` é exclusivo (`< 2_147_483_648.0`).
- `f32::clamp` devolve `NaN` para `NaN`: por isso `PixelsPerCell::clamped` trata `NaN` antes.
- A regra do nome do mapa mora só no `DocumentName`: `library` o reexporta como `MapName` (e a api usa esse), nunca reescreve a faixa.
- `rustfmt` no `document/mod.rs` formata também os submódulos: rode-o só nos arquivos tocados ou devolva o CRLF dos outros com `git checkout --`.
