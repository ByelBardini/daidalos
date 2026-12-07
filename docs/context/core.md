# core (`daidalos-core`)

Rust puro com as regras que o app **e** o servidor usam. Hoje tem os valores do grid e do mundo, as formas (retângulo, elipse, polígono) e o snap, o `MapDocument` schema 4 (nome, grid, fundo e camadas de Chão com formas pintadas por `Paint`: cor ou textura, preenchimento e contorno opcionais) com a migração do 1, do 2 e do 3, e as regras da biblioteca (nomes de pasta e tag, limites, árvore de pastas, nome da cópia) e os comandos de camada e de forma com o histórico de desfazer/refazer; render e exportação ainda não existem (alvo na spec §4, §6, §7).

## Regras do crate

- Sem relógio, sem I/O, sem rede, sem ambiente, sem runtime assíncrono, sem sorteio global: tempo, ids e sementes chegam por parâmetro. O `crates/core/clippy.toml` proíbe `SystemTime`, `Instant`, `std::env`, `std::fs` e `std::net` (`disallowed-methods`/`disallowed-types`).
- Valores imutáveis: campo privado, construtor que recusa citando o valor e a faixa (`thiserror`), getter `get()`/`x()`/`y()`. Exceção: `GridSettings` tem campos públicos porque cada campo já é válido pelo próprio tipo.
- Serde nos valores que vão para o documento: o tipo validado desserializa por `#[serde(try_from = …, into = …)]`, então JSON inválido falha ao ler, nunca cria valor fora da faixa. Structs do documento usam `#[serde(deny_unknown_fields)]`.
- Sem `as` que trunque. Float → inteiro (que a std não tem por `TryFrom`) só depois de conferir a faixa, com `#[expect(clippy::as_conversions, clippy::cast_possible_truncation, reason = …)]` na linha (`geometry/world.rs::floor_to_i32`).
- Dependências: `serde`, `thiserror`, `uuid` (só como tipo dos ids `LayerId`/`ShapeId`; o app sorteia o v7); `image` (png/jpeg/webp, sem features padrão) e `sha2` só em `texture/` (o hash e o decode da textura importada; a exportação ainda não existe); `serde_json` só em `[dev-dependencies]` (testes de serde). O `clippy.toml` do core proíbe `Uuid::now_v7` e `Uuid::new_v4` (o `new_v4` com `allow-invalid`, porque a feature `v4` não está ligada): o core não sorteia id.

## Módulos

| Módulo | Arquivo | Tipos públicos |
| ------ | ------- | -------------- |
| `document` | `src/document/color.rs` | `Color` (RGB 8 bits; `rgb`, `from_hex`, `to_hex`, `red`/`green`/`blue`), `ColorError::InvalidHex { text }` |
| `document` | `src/document/map_document.rs` (testes em `map_document/tests.rs`) | `MapDocument` (`new`, `rename`, getters `schema_version`/`name`/`grid`/`background`/`layers`/`layer(id)`, `content_bounds`; `pub(crate)` `layers_mut`/`layer_mut` para os comandos), `MapDocumentError::{Migration, DuplicateLayerId { id }, DuplicateShapeId { id }}`, `DocumentName` (`new`, `as_str`, `MAX_CHARS`), `DocumentNameError::Length { length }`, `SchemaVersion` (`CURRENT`, `get`) |
| `document` | `src/document/ids.rs` | `LayerId` (`FIRST`), `ShapeId`: newtypes de `Uuid` (`from_uuid`, `as_uuid`, `Display`), serde texto; gerados por uma macro privada |
| `document` | `src/document/layer.rs` | `Layer` (`floor(id, name)`, getters `id`/`name`/`visible`/`locked`/`opacity`/`content`/`shapes`; `pub(crate)` `set_name`/`set_visible`/`set_locked`/`set_opacity`/`shapes_mut`, `first_floor`), `LayerContent::Floor { shapes }`, `LayerName` (`new`, `as_str`, `MAX_CHARS`), `LayerNameError::Length { length }` |
| `document` | `src/document/area_fill.rs` | `AreaFill` (`new(id, geometry, fill: Option<Paint>, stroke: Option<ShapeStroke>)`, os dois `None` valem, getters `id`/`geometry`/`fill() -> Option<&Paint>`/`stroke() -> Option<&ShapeStroke>`/`bounds`; muda-se construindo outra com o mesmo id; a leitura aceita também a forma do schema 3, `"fill":"#rrggbb"` e `"stroke":{"color":…}`, que vira `Paint::Solid`), `ShapeStroke { paint: Paint, width }` (campos públicos; não é `Copy`), `StrokeWidth` (`new`, `get`, `DEFAULT` 0,1), `StrokeWidthError::OutOfRange { value }` |
| `document` | `src/document/paint.rs` | `Paint::{Solid(Color), Texture { texture, scale, fallback }}` (`fallback_color()`, `is_texture()`); serde `{"kind":"color","color":…}` / `{"kind":"texture",…}` via cópia privada `PaintRepr`, `deny_unknown_fields`. Usado por `AreaFill` e `ShapeStroke` |
| `document` | `src/document/texture_ref.rs` | `TextureRef::{Builtin { id }, Upload { hash }}` (`kind` snake_case), `TextureId` (`new`, `as_str`), `ContentHash` (`from_hex`, `as_str`), `TextureScale` (`new`, `get`, `DEFAULT` 2), `TextureError::{InvalidId, InvalidHash, ScaleOutOfRange}` |
| `document` | `src/document/migration.rs` | `MigrationError::{FromTheFuture { found }, Unknown { found }, LayersInSchema1, MissingLayers { found }}`; privados: `RawMapDocument` (o documento como gravado, `layers` opcional), `UpgradedDocument` e `upgrade` |
| `document` | `src/document/grid.rs` | `Opacity`, `GridThickness`, `GridError`, `GridLineStyle { Line, Dotted }`, `GridSettings`, `MAP_BACKGROUND_DEFAULT` |
| `commands` | `src/commands/mod.rs` | `EditCommand::{AddLayer { layer, index }, RemoveLayer { id }, RenameLayer { id, name }, MoveLayer { id, to_index }, SetLayerVisible { id, visible }, SetLayerLocked { id, locked }, SetLayerOpacity { id, opacity }, AddShape { layer, shape }, RemoveShapes { layer, ids }, RestoreShapes { layer, shapes: Vec<(usize, AreaFill)> }, ReplaceGeometry { layer, changes: Vec<(ShapeId, ShapeGeometry)> }, SetShapeStyle { layer, ids, fill: Option<Option<Paint>>, stroke: Option<Option<ShapeStroke>> }, RestoreStyles { layer, styles: Vec<(ShapeId, Option<Paint>, Option<ShapeStroke>)> }, Batch(Vec<EditCommand>)}`, `apply(self, &mut MapDocument) -> Result<EditCommand, CommandError>` (devolve o inverso) |
| `commands` | `src/commands/error.rs` | `CommandError::{LayerNotFound { id }, LayerLocked { id }, ShapeNotFound { id }, IndexOutOfRange { index, len }, DuplicateId { id: Uuid }}` |
| `commands` | `src/commands/history.rs` | `History` (`new(limit)`, `Default` = 200, `execute`, `undo`/`redo` → `Ok(false)` sem passo, `can_undo`, `can_redo`), `HISTORY_LIMIT` (200) |
| `commands` | `src/commands/layer_commands.rs` | privado: uma função por operação de camada; `pub(super)` `existing_layer_mut` e `document_has_shape` para os comandos de forma |
| `commands` | `src/commands/shape_commands.rs` (testes em `shape_commands/tests.rs`) | privado: uma função por comando de forma; `rewrite_shapes<T>` serve `ReplaceGeometry` e `RestoreStyles` |
| `texture` | `src/texture/image_check.rs` | `check_texture_image(&[u8]) -> Result<TextureImage, TextureImageError>`: confere o tamanho antes de decodificar e as dimensões pelo cabeçalho antes do decode completo (PNG, JPEG, WebP); `TextureImage { hash: ContentHash (sha-256), width, height, average: Color }`, `MAX_TEXTURE_BYTES` (4 MiB), `MAX_TEXTURE_SIDE` (2048), `TextureImageError::{TooManyBytes, UnsupportedFormat, TooLarge, Empty, Decode { len, reason }, Hash}` (não é `Eq`) |
| `geometry` | `src/geometry/world.rs` | `WorldPoint` (`new`, `x`, `y`, `offset(dx, dy)`), `CellCoord`, `WorldError` |
| `geometry` | `src/geometry/world_rect.rs` | `WorldRect` (`from_corners`, `min`, `max`, `width`, `height`, `center`, `union`, `intersects`, `contains`) |
| `geometry` | `src/geometry/shape.rs` (testes em `shape/tests.rs`) | `ShapeGeometry` (`rect`, `ellipse`, `polygon`, `view`, `bounds`, `contains`, `translated`, `fitted`), `ShapeView<'_>::{Rect, Ellipse { center, rx, ry }, Polygon(&[WorldPoint])}`, `ShapeError::{Rect, Ellipse, TooFewPoints, ZeroArea, World}` |
| `geometry` | `src/geometry/polygon.rs` | privado: `signed_area` (shoelace), `contains_even_odd` |
| `geometry` | `src/geometry/snap.rs` | `snap_to_grid` |
| `geometry` | `src/geometry/pixels_per_cell.rs` | `PixelsPerCell`, `PixelsPerCellError` |
| `library` | `src/library/names.rs` | `MapName`/`MapNameError` (reexport de `DocumentName`/`DocumentNameError`), `FolderName`, `FolderNameError::Length { length }`, `TagName` (`folded`), `TagNameError::Length { length }`, `MAX_TAGS_PER_MAP` (20), `MAX_FOLDER_DEPTH` (16), `copy_name` |
| `library` | `src/library/folder_tree.rs` | `FolderTree<Id>` (`new`, `depth`, `subtree_height`, `descendants`, `check_move`, `check_create`), `FolderTreeError<Id>::{MissingParent, Cycle}`, `FolderMoveError<Id>::{IntoItself, TooDeep, UnknownFolder}` |

Os submódulos são privados; tudo sai por `pub use` em `document/mod.rs`, `geometry/mod.rs`, `library/mod.rs` e `texture/mod.rs` (`daidalos_core::document::Color`, `daidalos_core::geometry::PixelsPerCell`).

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
| `SchemaVersion` | `1..=CURRENT` (hoje 4) na leitura | `map document schema_version must be <= 4, got <v>` (futura) · `… must be 1..=4, got 0` · `map document schema_version 1 has no layers` · `map document schema_version 2 needs layers` | número; escreve sempre `CURRENT` |
| `LayerName` | 1..=80 `char` depois do trim das pontas | `layer name must have 1..=80 characters after trimming, got <n>` | texto |
| `TextureId` | 1..=40 `char` de `a-z`, `0-9`, `-` | `texture id must be 1..=40 chars of a-z, 0-9 or '-', got "<texto>"` | texto |
| `ContentHash` | 64 dígitos hex (sha-256); maiúsculos viram minúsculos | `content hash must be 64 hex digits (sha-256), got "<texto>"` | texto |
| `TextureScale` | `0.25..=8.0` células por ladrilho; padrão 2 (`NaN` recusado) | `texture scale must be 0.25..=8.0 cells per tile, got <v>` | número |
| `StrokeWidth` | `(0.0, 1.0]` célula; padrão 0,1 | `stroke width must be (0.0, 1.0] cells, got <v>` (`NaN` recusado) | número |
| `LayerId`, `ShapeId` | `Uuid`; únicos no documento (forma: no documento inteiro, não só na camada) | `map document has duplicate layer id <id>` · `map document has duplicate shape id <id>` | texto `"00000000-0000-7000-8000-000000000001"` |
| `GridLineStyle` | `Line` (padrão), `Dotted` | — | `"line"`, `"dotted"` |
| `WorldPoint` | `x`, `y` finitos, em células | `world point must have finite coordinates, got (<x>, <y>)` | par `[x, y]`; não finito (`[1e40, 0]`) falha ao ler |
| `WorldRect` | `min <= max` em cada eixo; largura/altura 0 aceitas | — (normaliza os cantos) | `{"min":[x,y],"max":[x,y]}`; cantos trocados normalizam ao ler |
| `ShapeGeometry` retângulo | largura e altura `> 0` | `rectangle must have width and height > 0 cells, got <w> × <h>` | `{"kind":"rect","min":[1,1],"max":[9,7]}` |
| `ShapeGeometry` elipse | raios finitos `> 0`; caixa finita | `ellipse radii must be > 0 cells, got (<rx>, <ry>)` | `{"kind":"ellipse","center":[5,4],"radii":[1.5,1.5]}` |
| `ShapeGeometry` polígono | `>= 3` pontos distintos e área `> 0`; autointerseção aceita | `polygon must have >= 3 distinct points, got <n>` · `polygon must have area > 0 cells², got <a>` | `{"kind":"polygon","points":[[9,3],[11,3],[11,1.5]]}` |
| `CellCoord` | `i32` por eixo, negativos incluídos | `CellCoord::containing` fora de `i32`: `world point must lie within i32 cell range, got (<x>, <y>)` | — (ainda não) |
| `PixelsPerCell` | `10..=400`; `MIN` 10, `MAX` 400, `DEFAULT` 70 (= 100 %) | `pixels per cell must be 10..=400, got <v>` | — (não vai para o documento) |

- `CellCoord::containing(point)` arredonda para baixo: `(-0.5, 2.99)` → `(-1, 2)`.
- `PixelsPerCell::clamped(v)` traz qualquer valor para a faixa (zoom da roda passando do limite); `NaN` vira `MIN`.

## Formas e snap

- `ShapeGeometry` tem campos privados; quem desenha lê por `view()` (`ShapeView`). A caixa (`bounds`) é calculada no construtor e guardada. JSON lido passa pelo construtor (`try_from` de um `RawShape` com `tag = "kind"`, `deny_unknown_fields`).
- `contains`: retângulo com a borda; elipse `((x−cx)/rx)² + ((y−cy)/ry)² <= 1`; polígono pela **even-odd** (raio horizontal, paridade) — a mesma regra do `fill-rule="evenodd"` do SVG e do `FillRule::EvenOdd` do tiny-skia. O miolo de um pentagrama fica fora.
- `translated(dx, dy)` e `fitted(from, to)` passam pelo mesmo mapa afim por eixo (`to.min + (p − from.min) × escala`; raios × |escala|) e reconstroem pelo construtor: resultado degenerado (caixa `to` de largura 0) recusa com o erro da forma; `from` sem largura dá `ShapeError::World` (escala infinita).
- `snap_to_grid(point)`: cada eixo no múltiplo de 0,5 célula mais próximo (cantos, centros, meios das bordas) por `(2·v).round() / 2`; empate para longe do zero (`0.25` → `0.5`, `-0.25` → `-0.5`). Recusa só quando `2·v` estoura `f32`.

## Padrões

- `GridSettings::default()`: cor `#000000`, opacidade 0,25, espessura 0,02 célula, `GridLineStyle::Line`, visível. JSON: `{"color":"#000000","opacity":0.25,"thickness":0.02,"style":"line","visible":true}`.
- `MAP_BACKGROUND_DEFAULT`: pergaminho `#d9cfb8` (o mapa claro dentro da moldura escura).

## Documento do mapa

- `MapDocument::new(name)` nasce com `SchemaVersion::CURRENT`, `GridSettings::default()`, `MAP_BACKGROUND_DEFAULT` e uma camada de Chão vazia "Chão" com id `LayerId::FIRST`, visível, destravada, opacidade 1; `rename` troca só o nome. Campos privados, `deny_unknown_fields`. Fora do crate é só leitura: a mutação (`layers_mut`, `layer_mut`, os setters `pub(crate)` da `Layer`) existe para os comandos de undo/redo (`commands`); o `#[allow(dead_code, reason)]` dos dois `impl` (em `layer.rs` e `map_document.rs`) ficou sem motivo, porque todos já têm uso, e pode sair.
- Camadas de baixo para cima (a última desenha por cima); as formas da camada idem. `layers: []` é válido. Hoje só `LayerContent::Floor { shapes: Vec<AreaFill> }` (serde `{"kind":"floor","shapes":[…]}`); os outros tipos entram com outro schema.
- `LayerId::FIRST` = `00000000-0000-7000-8000-000000000001` é constante porque a migração roda dentro do `serde` (sem parâmetro) e o core não sorteia; o id só precisa ser único no documento, e as camadas novas vêm do app com v7.
- `content_bounds()`: união das caixas (`ShapeGeometry::bounds`, sem a espessura do contorno) das formas das camadas **visíveis**; `None` sem forma visível ("Enquadrar tudo").
- Leitura por um caminho só: `#[serde(try_from = "RawMapDocument")]` → `upgrade` aplica os passos até `CURRENT` → ids únicos (camada e forma) → `MapDocument`. O erro é `MapDocumentError` (a `MigrationError` vai dentro, transparente). Escrita direta, com o `schema_version` atual.
- Migração 1 → 2: o schema 1 sem `layers` ganha a camada "Chão" (`LayerId::FIRST`); schema 1 com `layers` → `LayersInSchema1`; schema 2 sem `layers` → `MissingLayers { found: 2 }`. Migração 2 → 3: só o número (o `fill` virou opcional; o do schema 2 sempre existe e abre ligado). Migração 3 → 4: `"fill":"#rrggbb"` e `"stroke":{"color":…,"width":…}` viram `Paint::Solid` com a mesma cor e espessura (`"fill":null` segue sem pintura); o passo mora na leitura de `AreaFill` (`FillInput`/`StrokeInput` em `area_fill.rs`), `upgrade` só aceita a versão. Consequência: um documento declarado schema 4 com a forma antiga também abre. Polígono inválido dentro do JSON falha a leitura (o construtor da forma vale no documento).
- **Mudou a forma do documento** (campo novo, tipo de camada): sobe `SchemaVersion::CURRENT`, o `RawMapDocument` passa a aceitar as versões antigas e `upgrade` ganha o passo. Arquivo antigo continua abrindo.
- JSON de referência do schema 4 (testes do core e do server): `{"schema_version":4,"name":"Cripta do Rei Afogado","grid":{"color":"#000000","opacity":0.25,"thickness":0.02,"style":"line","visible":true},"background":"#d9cfb8","layers":[{"id":"00000000-0000-7000-8000-000000000001","name":"Chão","visible":true,"locked":false,"opacity":1.0,"content":{"kind":"floor","shapes":[]}}]}`.
- Forma do schema 4: `{"id":…,"geometry":{…},"fill":{"kind":"color","color":"#8a8273"},"stroke":{"paint":{"kind":"texture","texture":{"kind":"builtin","id":"pedra-lisa"},"scale":2.0,"fallback":"#8a8273"},"width":0.1}}`.
- JSON do schema 1 (só leitura; abre como o de cima): `{"schema_version":1,"name":"Cripta do Rei Afogado","grid":{…padrão…},"background":"#d9cfb8"}`.
- Forma no JSON: `{"id":"<uuid>","geometry":{"kind":"rect","min":[1.0,1.0],"max":[9.0,7.0]},"fill":"#8a8273","stroke":{"color":"#5b564d","width":0.1}}` (`"stroke":null` sem contorno; `"fill":null` só contorno).

## Comandos e histórico

- Toda edição do documento é um `EditCommand`; `apply` consome o comando e devolve o **inverso** (aplicar o inverso volta o documento exato, `assert_eq!` do documento inteiro). Comando recusado não muda o documento.
- Inversos: `AddLayer` ↔ `RemoveLayer` (o `RemoveLayer` devolve `AddLayer` com a camada inteira, formas incluídas, e o índice de antes); `MoveLayer` devolve `MoveLayer` para o índice de origem; os `Set*`/`RenameLayer` devolvem o mesmo comando com o valor antigo.
- Índices de baixo para cima (0 = embaixo). `AddLayer` aceita `0..=len`; `MoveLayer` aceita `0..=len−1` (a lista sem a camada) e o erro cita esse tamanho: `IndexOutOfRange { index: 3, len: 2 }` num mapa de 3 camadas. Mensagem: `layer index must be 0..=<len>, got <index>`.
- `AddLayer` recusa `DuplicateId` se o id da camada **ou** de alguma forma dela já existe no documento (o documento com id repetido não abre). `DuplicateId` guarda o `Uuid` porque serve a camada e a forma.
- Camada travada aceita todos os comandos de camada (senão não destrava); a recusa `LayerLocked` é só para os comandos de forma — **todos** eles, inversos (`RestoreShapes`, `RestoreStyles`) incluídos.
- Comandos de forma conferem tudo antes de mexer, nesta ordem: camada (`LayerNotFound`) → trava (`LayerLocked`) → ids (`ShapeNotFound` no primeiro id fora da camada, inclusive id de outra camada; `DuplicateId` para id já usado em qualquer camada) → posições (`IndexOutOfRange`).
- Inversos de forma: `AddShape` (no topo da camada) ↔ `RemoveShapes`; `RemoveShapes` (ids em qualquer ordem) devolve `RestoreShapes` com `(índice de antes, forma)` em ordem crescente, que insere em ordem (a n-ésima aceita `0..=` tamanho + n); `ReplaceGeometry` devolve `ReplaceGeometry` com as geometrias antigas; `SetShapeStyle` (`None` = não mexe, `Some(None)` = tira o preenchimento ou o contorno) devolve `RestoreStyles` com o estilo de antes de cada forma; o `fill` e o `stroke.paint` são `Paint` (cor ou textura), então trocar o contorno de cor para textura mantém a espessura e o inverso devolve o documento idêntico. Mover e redimensionar: o app calcula a geometria com `ShapeGeometry::translated`/`fitted` e manda um `ReplaceGeometry` (um passo para a seleção inteira).
- `AreaFill` não tem setter: trocar geometria ou estilo constrói `AreaFill::new(id, …)` com o mesmo id e escreve por `Layer::shapes_mut()`.
- `Batch(Vec)`: um passo só. Aplica em ordem; o inverso é `Batch` dos inversos do último para o primeiro. Se um falha, desfaz os já aplicados e devolve o erro (atômico). O desfazer interno usa `expect` com motivo: o inverso de um comando recém-aplicado sempre vale.
- `History`: guarda os inversos (`VecDeque`, até `limit`; passou, descarta o mais antigo) e a pilha de refazer. `execute` aplica, guarda e limpa o refazer; erro não muda documento nem histórico. `undo`/`redo` clonam o passo antes de aplicar: se o documento mudou fora do histórico e o passo falha, o passo fica e o erro sobe.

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
- A área do polígono é a do shoelace (com sinal, depois `abs`): um laço simétrico (gravata `[(0,0),(2,2),(2,0),(0,2)]`) tem área 0 e é recusado, mesmo pintando duas metades. O pentagrama tem área ≠ 0 e passa.
- `!(x > 0.0)` dispara o `clippy::neg_cmp_op_on_partial_ord`: para recusar `NaN` junto escreva `x.is_nan() || x <= 0.0`.
- `WorldRect::center` soma as metades (`min/2 + max/2`); `(min + max) / 2` estoura perto de `f32::MAX`.
- A regra do nome do mapa mora só no `DocumentName`: `library` o reexporta como `MapName` (e a api usa esse), nunca reescreve a faixa.
- `rustfmt` no `document/mod.rs` formata também os submódulos: rode-o só nos arquivos tocados ou devolva o CRLF dos outros com `git checkout --`.
- `assert!(x.is_empty())` dispara o `clippy::assert_is_empty` (Rust 1.99) nos testes: escreva `assert_eq!(x, [])`.
- Um path de `disallowed-methods` que não existe (método atrás de feature desligada, como `Uuid::new_v4` sem `v4`) dá aviso do Clippy; marque a entrada com `allow-invalid = true`.
