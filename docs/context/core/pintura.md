# core: traço, células e item de chão

O item da camada de Chão (`AreaFill`, schema 11) e os valores da pintura dele (hub: [`../core.md`](../core.md)).

## Tipos

| Arquivo | Tipos públicos |
| ------- | -------------- |
| `src/document/brush.rs` | `BrushWidth` (`new`, `get`, `DEFAULT` 2), `Softness` (`new`, `get`, `DEFAULT` 0, `edge(width)`), `SoftEdge { core_width, deviation }`, `BrushPath` (`new`, `points`, `width`, `softness`), `BrushError::{Width, Softness, NoPoints}` |
| `src/document/floor_geometry.rs` (testes em `floor_geometry/tests.rs`) | `FloorGeometry::{Shape(ShapeGeometry), Brush(BrushPath), Cells(CellSet)}` (`From<ShapeGeometry>`, `bounds`, `contains`, `distance_to`, `shape()`), `CellSet` (`new`, `cells`), `CellSetError::{Empty, Duplicate { x, y }}` |
| `src/geometry/polyline.rs` | só no crate: `distance_to_polyline` (aberta), `distance_to_ring` (fechada) |
| `src/geometry/world.rs` | `CellCoord::bounds()` (o quadrado da célula); serde `[x, y]` |

## Valores e faixas

| Valor | Faixa | Recusa (mensagem) | Serde |
| ----- | ----- | ----------------- | ----- |
| `BrushWidth` | `0.25..=10.0` células; padrão 2 | `brush width must be 0.25..=10 cells, got <v>` (`NaN` recusado) | número |
| `Softness` | `0.0..=1.0`; padrão 0 (borda dura) | `softness must be 0.0..=1.0, got <v>` (`NaN` recusado) | número |
| `BrushPath` | `>= 1` ponto (um ponto = bolinha) | `brush stroke must have >= 1 point, got 0` | `{"points":[[0,0],[2,1]],"width":2.0,"softness":0.5}` |
| `CellSet` | `>= 1` célula, sem repetir; mantém a ordem | `cell patch must have >= 1 cell, got 0` · `cell patch has duplicate cell (<x>, <y>)` | `[[0,0],[1,0]]` |
| `FloorGeometry` | a da variante | a mensagem do construtor da variante | etiqueta `kind`: `rect`/`ellipse`/`polygon` como `ShapeGeometry`, `{"kind":"brush",…}` com os campos do `BrushPath`, `{"kind":"cells","cells":[…]}` |

## Pintura por textura (`Paint::Texture`)

`src/document/paint.rs`: `{ texture, scale, fallback, rotation: Rotation, offset: TextureOffset }`, usada por forma, contorno, traço, células e parede.

- `rotation` (graus, o mesmo `Rotation` dos objetos) e `offset` (`[x, y]` em células, cada eixo `-8..=8`) só são gravados quando ≠ 0; ausentes leem como 0, então o mapa sem eles grava os mesmos bytes (dentro do schema 12, sem migração própria).
- Coordenada no ladrilho = `R(−rotation) · (mundo − offset) / scale`: o giro é em torno da origem do mundo deslocada.
- No app, trocar a textura ou a escala pelo seletor mantém o giro e o deslocamento (`keeping_turn` e `with_scale` em `frame/texture_tab.rs`); com pinturas diferentes na seleção, a escolhida entra sem eles.
- `Paint` maior deixou `EditCommand` com mais de 200 bytes sobre a outra variante: `ObjectRelease` e `SelectionRelease` levam `#[expect(clippy::large_enum_variant)]`.

## Contas

- `Softness::edge(width)`: `feather = softness × width / 2`; `core_width = width − feather`; `deviation = feather / 4`. Largura 2: desfoque 0 → `(2, 0)`; 1 → `(1, 0.25)`.
- `FloorGeometry::bounds`: o traço soma meia largura em volta dos pontos; a célula `(x, y)` ocupa até `(x+1, y+1)`.
- `contains` inclui a borda; `distance_to` é 0 dentro (traço: distância ao caminho − meia largura; elipse: bisseção no ângulo do ponto mais próximo).

## Item de chão (`AreaFill`)

`src/document/area_fill.rs` (testes em `area_fill/tests.rs`), com `area_fill/stroke.rs` e `area_fill/erasure.rs`. `LayerContent::Floor { shapes }`: forma, traço e células na mesma lista, na ordem de pintura.

- `new(id, geometry: impl Into<FloorGeometry>, fill: Option<Paint>, stroke: Option<ShapeStroke>)`, os dois `None` valem; traço e células usam `fill` e não têm contorno (o construtor não impõe). Getters `id`, `geometry`, `fill`, `stroke`, `erasures`, `bounds` (sem contorno e sem descontar recorte).
- `group()` / `with_group(Option<GroupId>)` (schema 11, `"group"` só quando há); toda cópia abaixo mantém o grupo.
- Cópias, que mantêm os recortes: `with_style(fill, stroke)`, `with_geometry(geometry)` (recortes ficam onde estão), `erased(BrushPath)` (mais um) e `moved_to(ShapeGeometry) -> Result<Self, WorldError>` (os pontos dos recortes vão pelo mapa afim da caixa antiga para a nova, o `AffineMap` de `geometry/shape.rs`; a largura não muda).
- `touched_by(&BrushPath)`: amostra o caminho a passo `<= min(largura/4, 0.25)`; verdadeiro se uma amostra fica a `<= largura/2` da geometria (contorno soma meia espessura). Não olha os recortes já feitos.
- `paints(point)`: `geometry.contains(point)` e nenhum recorte a `<= core_width/2` do ponto.
- `ShapeStroke { paint, width }` (campos públicos; não é `Copy`), `StrokeWidth` (`new`, `get`, `DEFAULT` 0,1), `StrokeWidthError::OutOfRange { value }`.
- JSON: `{"id":…,"geometry":{"kind":…},"fill":…,"stroke":…,"erasures":[{"points":[[1,1],[2,1]],"width":1.0,"softness":0.0}]}`; `erasures` só aparece quando há recorte. A leitura aceita também o schema 3 (`"fill":"#rrggbb"`, `"stroke":{"color":…}` → `Paint::Solid`).
