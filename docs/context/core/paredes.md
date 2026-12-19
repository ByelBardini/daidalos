# core: paredes e aberturas (geometria e edição)

Funções puras: a geometria em `crates/core/src/geometry/` (`daidalos_core::geometry`) e a edição da `Wall` em `document/wall_edit.rs`; o editor do app as reusa. Tipos, faixas e comandos: [`../core.md`](../core.md).

## `wall_pieces(&Wall) -> Vec<Vec<WorldPoint>>`

- Os trechos visíveis: a polilinha menos os vãos (`center × comprimento ± largura/2`, limitado ao segmento). Cada trecho é uma lista de pontos.
- Trecho que atravessa um vértice o mantém no meio (a junta não se perde).
- Sem abertura: um trecho com os pontos da parede; a fechada repete o primeiro ponto no fim.
- Fechada com vão: os trechos que se encontram no ponto de fechamento viram um só (começa depois do vão final e termina antes do vão inicial).
- Vão encostado na ponta de um segmento (tolerância 1e-4) não gera trecho de comprimento 0. Aberturas fora de ordem são ordenadas.

- `opening_gap(&Wall, &Opening) -> Option<(WorldPoint, WorldPoint)>` (`pub(crate)`, no mesmo arquivo): as pontas do vão no eixo, a mesma conta dos trechos; o `.lkmap` tira daí as portas e janelas.

## `nearest_segment(walls, point, reach) -> Option<SegmentHit>`

- `SegmentHit { wall_index, segment, distance, fraction }`: o segmento mais próximo com `distance <= reach`; `fraction` é a projeção do ponto limitada a 0..=1.
- Empate: a primeira parede e o primeiro segmento (comparação estrita).

## `slot_along(segment: WallSegment, from, to, snap) -> Option<OpeningSlot>`

- `from`/`to`: distâncias ao longo do segmento; `from` é a âncora do arraste, `to` o ponto móvel (arrastar para trás é válido).
- `OpeningSlot { center: SegmentFraction, width: OpeningWidth }`. Com `snap`, as pontas vão para passos de 0,5; largura 0,5..=4; nunca além das pontas (arrastar além do fim trava no fim; centro que cairia fora desliza para dentro).
- `from == to`: largura 1 (ou o comprimento, se menor) centrada no ponto encaixado.
- `None` quando o segmento tem menos de 0,5.

## Abertura (schema 12, `document/opening.rs`)

- `Opening` guarda `sprite` (`OpeningSprite`, serde `snake_case`), `open`, `flip_x` (dobradiça na outra ponta) e `flip_y` (abre para o outro lado). `sprite` é sempre gravado; os booleanos, só quando `true`. Ausentes na leitura: o desenho padrão do tipo (`door_wood`, `window_glass`) e `false`.
- `Wall::new` recusa desenho do outro tipo (`SpriteOfAnotherKind`) e janela aberta (`OpenWindow`).
- `with_kind(kind)`: desenho padrão do novo tipo e `open = false`; os espelhos ficam; mesmo tipo, nada muda.
- Toda edição da `Wall` mantém os quatro campos.
- Efeito: o render desenha o sprite por `opening_layout` e a porta aberta deixa a luz passar ([`render.md`](render.md), [`iluminacao.md`](iluminacao.md)). O viewport do editor usa a mesma conta ([`../editor/paredes.md`](../editor/paredes.md)).

## `opening_layout(&Wall, &Opening) -> Option<OpeningLayout>` (`geometry/opening_layout.rs`)

A **única** conta do desenho da abertura (exportação, SVG, área do mapa). `None` quando o segmento não existe.

- `OpeningLayout { slices: Vec<SpriteSlice>, jambs: [[WorldPoint; 4]; 2], bounds: WorldRect }`.
- `SpriteSlice { from, to, transform: [f32; 6] }`: trecho horizontal da imagem (0..1) e o quadro unitário levado ao mundo, na ordem do `matrix()` do SVG (`x = a·u + c·v + e`, `y = b·u + d·v + f`); `at(u, v)` faz a conta. `v` = 0 é o alto da imagem.
- Altura = espessura + 0,36, centrada no eixo. Pontas de `min(0,25, folha / 2)` (imagem 0..0,25 e 0,75..1); o meio (0,25..0,75) estica e é omitido com largura 0.
- Folha: começa na dobradiça e vai para `u` crescente. `flip_x` põe a dobradiça na outra ponta; `flip_y` vira o baixo da imagem (e o lado de abrir) da normal positiva `(-dy, dx)` para a negativa.
- Aberta: 90° em torno da ponta da dobradiça (no eixo), para o lado de abrir.
- `door_double`: duas folhas de meio vão, espelhadas, cada uma na sua ponta.
- Batentes: 0,08 ao longo (por dentro do vão) × espessura + 0,1 através.
- `bounds`: os quadros inteiros das fatias (transparência incluída) mais os batentes.

## Espelho e ordem

- `MirrorAxis::Horizontal` troca esquerda e direita (vira o `x`); `Vertical`, cima e baixo. `pivot` é um ponto do eixo; o espelho é o `AffineMap` de escala −1.
- `ShapeGeometry::mirrored(axis, pivot)` e `AreaFill::mirrored(axis, pivot)`: os recortes da borracha vão junto; pintura e grupo não mudam (a textura segue ancorada no mapa). Em mancha de **células** o pivô vai para a meia célula mais próxima (os recortes usam o mesmo): quem espelha uma seleção mista e quer tudo alinhado passa um pivô já em meia célula.
- `Wall::mirrored(axis, pivot) -> Result<Wall, WallMirrorError>`: os pontos guardam a ordem, então `segment`, `center`, `flip_x`, `open` e grupo ficam e `flip_y` inverte; o `opening_layout` da espelhada é o reflexo do da original.
- O espelho não é comando: quem edita monta os itens novos e manda `ReplaceShapes`/`ReplaceWalls`.
- Ordem: `ArrangeShapes { layer, order: Vec<(usize, ShapeId)> }` e `ArrangeWalls { layer, order: Vec<(usize, WallId)> }`, como o `ArrangeObjects` (conta única em `commands/shape_commands/arrange.rs`): cada id vai à posição pedida (0 = embaixo) e o inverso é o mesmo comando com as posições de antes. Recusas: camada de outro tipo, travada, `ShapeNotFound`/`WallNotFound`, `DuplicateId` (id repetido na lista) e `ObjectPositionOutOfRange` (posição repetida ou fora; vale para os três).

## Corte pela Borracha (`document/wall_cut.rs`)

- `wall.cut(path, width, keep, new_id) -> Option<Vec<Wall>>`: tira o trecho do **eixo** a menos de `width / 2` do caminho (a espessura da parede não conta; `path` de um ponto é o clique). `width` é `BrushWidth`; `new_id: impl FnMut() -> WallId`.
- `None` = nada atingido (caminho longe, vazio, só encostando, ou todo dentro de um vão de `keep`); lista vazia = a parede some. Também `None`, sem perder pedaço, se o arredondamento fizer `Wall::new` recusar um deles.
- Pedaços na ordem do eixo: o primeiro mantém o id, os outros pedem `new_id()`; espessura, pintura e grupo ficam. Pedaço menor que 0,25 célula sai junto.
- Fechada vira aberta: o resto do fim e o do começo são um pedaço só, que passa pelo ponto de fechamento (vai por último na lista).
- `keep: &[Opening]` (aberturas **desta** parede, ainda nela ou já tiradas): o vão não é cortado. Para "a borracha na porta tira só a porta": `openings_under`, tirar cada uma com `with_opening_removed` e cortar passando as tiradas em `keep`.
- Abertura segue para o pedaço que a contém inteira, com `segment`/`center` recalculados no mesmo lugar do mundo; a cortada em parte e fora de `keep` some.
- `wall.openings_under(path, width) -> Vec<OpeningId>`: as aberturas cujo vão o trecho alcançado invade (encostar na beira não conta).
- Contas por comprimento ao longo do eixo (`wall_cut/axis.rs`); o alcance de cada pedaço do caminho é um intervalo por segmento, achado por busca sobre `distance_to_polyline` (`wall_cut/reach.rs`).

## Edição da `Wall` (`document/wall_edit.rs`)

Funções puras `impl Wall`: nenhuma muta `self`, todas passam por `Wall::new` (única fonte de validação) e devolvem `Result<Wall, WallEditError>`. A parede original fica intacta na recusa. Os comandos de parede recebem a `Wall` pronta: quem edita trata o `WallEditError` antes.

- `translated(dx, dy)`: desloca os pontos; as aberturas acompanham (mesmo `segment` e `center`).
- `with_point_moved(i, p)`: aberturas ficam na mesma fração; recusa se deixarem de caber.
- `with_point_inserted(segment, p)`: divide o segmento em `p` (projeção). Abertura inteira de cada lado vai para o segmento certo, com `center` recalculado pela posição absoluta; a que o ponto cortaria → `OpeningCrossesNewPoint`.
- `with_point_removed(i)`: junta os segmentos vizinhos (na fechada, tirar o ponto 0 funde o fechamento com o segmento 0) e reindexa as aberturas. Tirar a ponta de uma aberta apaga o segmento dela: com abertura nele → `OpeningOnRemovedSegment`. Pontos de menos → o `WallError` de `Wall::new`.
- `with_opening_added(o)`, `with_opening_replaced(id, o)`, `with_opening_removed(id)`; id inexistente → `opening <id> not found in wall <id>`; sobreposição e encaixe vêm de `Wall::new`.
- `with_style(thickness, paint)`.
- `group()` / `with_group(Option<GroupId>)`: o grupo (schema 11, campo `"group"` só quando há). Todas as edições acima o mantêm.
- `OpeningSpan::from_drag(wall, segment, start, end, snap)` → `slot_along` da geometria; `into_opening(id, kind)` monta a `Opening` fechada, sem espelho, com o desenho padrão do tipo.
- Erros: `WallEditError` (`Wall(WallError)`, `Point(WorldError)`, `PointOutOfRange`, `SegmentOutOfRange`, `OpeningNotFound`, `OpeningCrossesNewPoint`, `OpeningOnRemovedSegment`).
