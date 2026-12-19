# core: paredes e aberturas (geometria e edição)

Funções puras: a geometria em `crates/core/src/geometry/` (`daidalos_core::geometry`) e a edição da `Wall` em `document/wall_edit.rs`; o editor do app as reusa. Tipos, faixas e comandos: [`../core.md`](../core.md).

## `wall_pieces(&Wall) -> Vec<Vec<WorldPoint>>`

- Os trechos visíveis: a polilinha menos os vãos (`center × comprimento ± largura/2`, limitado ao segmento). Cada trecho é uma lista de pontos.
- Trecho que atravessa um vértice o mantém no meio (a junta não se perde).
- Sem abertura: um trecho com os pontos da parede; a fechada repete o primeiro ponto no fim.
- Fechada com vão: os trechos que se encontram no ponto de fechamento viram um só (começa depois do vão final e termina antes do vão inicial).
- Vão encostado na ponta de um segmento (tolerância 1e-4) não gera trecho de comprimento 0. Aberturas fora de ordem são ordenadas.

## `nearest_segment(walls, point, reach) -> Option<SegmentHit>`

- `SegmentHit { wall_index, segment, distance, fraction }`: o segmento mais próximo com `distance <= reach`; `fraction` é a projeção do ponto limitada a 0..=1.
- Empate: a primeira parede e o primeiro segmento (comparação estrita).

## `slot_along(segment: WallSegment, from, to, snap) -> Option<OpeningSlot>`

- `from`/`to`: distâncias ao longo do segmento; `from` é a âncora do arraste, `to` o ponto móvel (arrastar para trás é válido).
- `OpeningSlot { center: SegmentFraction, width: OpeningWidth }`. Com `snap`, as pontas vão para passos de 0,5; largura 0,5..=4; nunca além das pontas (arrastar além do fim trava no fim; centro que cairia fora desliza para dentro).
- `from == to`: largura 1 (ou o comprimento, se menor) centrada no ponto encaixado.
- `None` quando o segmento tem menos de 0,5.

## Edição da `Wall` (`document/wall_edit.rs`)

Funções puras `impl Wall`: nenhuma muta `self`, todas passam por `Wall::new` (única fonte de validação) e devolvem `Result<Wall, WallEditError>`. A parede original fica intacta na recusa. Os comandos de parede recebem a `Wall` pronta: quem edita trata o `WallEditError` antes.

- `translated(dx, dy)`: desloca os pontos; as aberturas acompanham (mesmo `segment` e `center`).
- `with_point_moved(i, p)`: aberturas ficam na mesma fração; recusa se deixarem de caber.
- `with_point_inserted(segment, p)`: divide o segmento em `p` (projeção). Abertura inteira de cada lado vai para o segmento certo, com `center` recalculado pela posição absoluta; a que o ponto cortaria → `OpeningCrossesNewPoint`.
- `with_point_removed(i)`: junta os segmentos vizinhos (na fechada, tirar o ponto 0 funde o fechamento com o segmento 0) e reindexa as aberturas. Tirar a ponta de uma aberta apaga o segmento dela: com abertura nele → `OpeningOnRemovedSegment`. Pontos de menos → o `WallError` de `Wall::new`.
- `with_opening_added(o)`, `with_opening_replaced(id, o)`, `with_opening_removed(id)`; id inexistente → `opening <id> not found in wall <id>`; sobreposição e encaixe vêm de `Wall::new`.
- `with_style(thickness, paint)`.
- `group()` / `with_group(Option<GroupId>)`: o grupo (schema 11, campo `"group"` só quando há). Todas as edições acima o mantêm.
- `OpeningSpan::from_drag(wall, segment, start, end, snap)` → `slot_along` da geometria; `into_opening(id, kind)` monta a `Opening`.
- Erros: `WallEditError` (`Wall(WallError)`, `Point(WorldError)`, `PointOutOfRange`, `SegmentOutOfRange`, `OpeningNotFound`, `OpeningCrossesNewPoint`, `OpeningOnRemovedSegment`).
