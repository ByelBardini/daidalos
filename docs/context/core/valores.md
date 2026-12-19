# Valores e faixas (`daidalos_core`)

Hub: [`../core.md`](../core.md).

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
| `SchemaVersion` | `1..=CURRENT` (hoje 11) na leitura | `map document schema_version must be <= 11, got <v>` (futura) · `… must be 1..=11, got 0` · `map document schema_version 1 has no layers` · `map document schema_version 2 needs layers` | número; escreve sempre `CURRENT` |
| `LayerName` | 1..=80 `char` depois do trim das pontas | `layer name must have 1..=80 characters after trimming, got <n>` | texto |
| `TextureId` | 1..=40 `char` de `a-z`, `0-9`, `-` | `texture id must be 1..=40 chars of a-z, 0-9 or '-', got "<texto>"` | texto |
| `ContentHash` | 64 dígitos hex (sha-256); maiúsculos viram minúsculos | `content hash must be 64 hex digits (sha-256), got "<texto>"` | texto |
| `TextureScale` | `0.25..=8.0` células por ladrilho; padrão 2 (`NaN` recusado) | `texture scale must be 0.25..=8.0 cells per tile, got <v>` | número |
| `TextureOffset` | cada eixo `-8..=8` células; padrão `[0, 0]` (`NaN` recusado) | `texture offset must be -8..=8 cells per axis, got <v>` | par `[x, y]`; só é gravado quando ≠ 0 |
| `StrokeWidth` | `(0.0, 1.0]` célula; padrão 0,1 | `stroke width must be (0.0, 1.0] cells, got <v>` (`NaN` recusado) | número |
| `LayerId`, `ShapeId` | `Uuid`; únicos no documento (forma: no documento inteiro, não só na camada) | `map document has duplicate layer id <id>` · `map document has duplicate shape id <id>` | texto `"00000000-0000-7000-8000-000000000001"` |
| `TintStrength` | `0.01..=1.0`; o 0 não existe (sem tinta é `None`) | `tint strength must be 0.01..=1.0, got <v>` (`NaN` recusado) | número |
| `WallThickness` | `(0.0, 1.0]` célula; padrão 0,2 | `wall thickness must be (0.0, 1.0] cells, got <v>` (`NaN` recusado) | número |
| `OpeningWidth` | `0.5..=4.0` células; padrão 1 | `opening width must be 0.5..=4.0 cells, got <v>` | número |
| `SegmentFraction` | `0.0..=1.0` do comprimento do segmento | `segment fraction must be 0.0..=1.0, got <v>` | número |
| `Wall` | aberta `>= 2` pontos, fechada `>= 3`; nenhum segmento de comprimento 0 (o de fechamento incluído) | `wall must have >= 2 distinct points, got <n>` · `closed wall must have >= 3 distinct points, got <n>` · `wall segment <i> has length 0: its two points are equal` | `{"id":…,"points":[[0,0],[6,0]],"closed":false,"thickness":0.2,"paint":{…},"openings":[…]}` |
| Abertura na `Wall` | `segment` existe; `center ± width/2` dentro do segmento (tolerância 1e-4); sem sobreposição no segmento (encostar vale); ids únicos na parede | `opening segment must be < <n>, got <i>` · `opening does not fit: segment <i> is <len> cells long, opening needs <w>` · `openings <a> and <b> overlap on segment <i>` · `wall has duplicate opening id <id>` | `{"id":…,"kind":"door","segment":0,"center":0.5,"width":1.0}` |
| `GridLineStyle` | `Line` (padrão), `Dotted` | — | `"line"`, `"dotted"` |
| `WorldPoint` | `x`, `y` finitos, em células | `world point must have finite coordinates, got (<x>, <y>)` | par `[x, y]`; não finito (`[1e40, 0]`) falha ao ler |
| `WorldRect` | `min <= max` em cada eixo; largura/altura 0 aceitas | — (normaliza os cantos) | `{"min":[x,y],"max":[x,y]}`; cantos trocados normalizam ao ler |
| `ShapeGeometry` retângulo | largura e altura `> 0` | `rectangle must have width and height > 0 cells, got <w> × <h>` | `{"kind":"rect","min":[1,1],"max":[9,7]}` |
| `ShapeGeometry` elipse | raios finitos `> 0`; caixa finita | `ellipse radii must be > 0 cells, got (<rx>, <ry>)` | `{"kind":"ellipse","center":[5,4],"radii":[1.5,1.5]}` |
| `ShapeGeometry` polígono | `>= 3` pontos distintos e área `> 0`; autointerseção aceita | `polygon must have >= 3 distinct points, got <n>` · `polygon must have area > 0 cells², got <a>` | `{"kind":"polygon","points":[[9,3],[11,3],[11,1.5]]}` |
| `CellCoord` | `i32` por eixo, negativos incluídos | `CellCoord::containing` fora de `i32`: `world point must lie within i32 cell range, got (<x>, <y>)` | par `[x, y]` (nas células do chão pintado) |
| `PixelsPerCell` | `10..=400`; `MIN` 10, `MAX` 400, `DEFAULT` 70 (= 100 %) | `pixels per cell must be 10..=400, got <v>` | — (não vai para o documento) |

- `CellCoord::containing(point)` arredonda para baixo: `(-0.5, 2.99)` → `(-1, 2)`.
- `PixelsPerCell::clamped(v)` traz qualquer valor para a faixa (zoom da roda passando do limite); `NaN` vira `MIN`.
