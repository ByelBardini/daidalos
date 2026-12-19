# core — objeto colocado

Os valores da camada de Objetos. No documento vivem em `LayerContent::Objects` (schema 7, ver [`documento.md`](documento.md)); o id é único no documento inteiro.

| Arquivo | Tipos públicos |
| ------- | -------------- |
| `src/document/placed_object.rs` (testes em `placed_object/tests.rs`) | `PlacedObject { id, asset, position, size, rotation, scale, flip_x, flip_y, light: Option<LightSource>, blocks_light, tint: Option<Tint>, group: Option<GroupId> }` (campos públicos; `oriented_box()`, `bounds()`, `contains(point)`), `ObjectSize` (`new`, `width`, `height`), `Rotation` (`new`, `degrees`, `Default` 0), `ObjectScale` (`new`, `get`, `DEFAULT` 1), `ObjectError::{InvalidAssetId, SizeOutOfRange, RotationNotFinite, ScaleOutOfRange}` |
| `src/document/object_ref.rs` | `ObjectRef::{Builtin { id }, Upload { hash: ContentHash }}` (`kind` snake_case), `ObjectAssetId` (`new`, `as_str`) |
| `src/document/ids.rs` | `ObjectId` |
| `src/geometry/oriented_box.rs` | `OrientedBox` (`new(center, half_width, half_height, degrees)`, `corners`, `contains`, `bounds`) |

## Faixas

| Valor | Faixa | Serde |
| ----- | ----- | ----- |
| `ObjectSize` | cada medida `0.1..=40` células, na escala 1 | `{"width":2.0,"height":1.0}` |
| `Rotation` | qualquer finito, normalizado em `0.0..360.0` | número |
| `ObjectScale` | `0.1..=10` | número |
| `ObjectAssetId` | a regra do `TextureId` (1..=40 de `a-z`, `0-9`, `-`) | texto |

JSON (desconhecido recusado; só `light` e `blocks_light` têm padrão, `null` e `false`, e são sempre escritos): `{"id":"<uuid>","asset":{"kind":"builtin","id":"mesa"},"position":[4.0,5.0],"size":{"width":2.0,"height":1.0},"rotation":90.0,"scale":1.0,"flip_x":false,"flip_y":false,"light":null,"blocks_light":false}`. `light` sai do centro do objeto e o raio não escala com ele; `blocks_light` faz a caixa girada projetar sombra ([`iluminacao.md`](iluminacao.md)).

## Geometria

- `position` é o centro. Os graus crescem de `+x` para `+y` (horário na tela, como o `rotate` do SVG).
- A caixa é `size × scale`; o espelhamento não a muda, e `contains` olha a caixa, não a transparência da imagem.
- `OrientedBox::corners`: sem giro, superior esquerdo → superior direito → inferior direito → inferior esquerdo. `contains` inclui a borda, com folga de `1e-4` célula (o cosseno de 90° não sai exato em `f32`).
- `OrientedBox::new` não valida: as medidas chegam válidas de quem chama.

## Dispersão

`src/geometry/scatter.rs` (testes em `scatter/tests.rs`): `scatter_along(path: &[WorldPoint], settings: &ScatterSettings, choices: usize, seed: u64) -> Vec<ScatterPlacement { position, choice, rotation, scale }>`.

- `ScatterSettings::new(radius, density, scales: RangeInclusive<f32>, random_rotation)`: raio `0.5..=10` células, densidade `1..=10`, extremos da escala dentro do `ObjectScale` e `min <= max`. Recusa com `ScatterError::{RadiusOutOfRange, DensityOutOfRange, ScaleRangeInverted, Scale(ObjectError)}`. Sem getters nem `Default`: os padrões do pincel são do app.
- Um carimbo no primeiro ponto e outro a cada `radius` células percorridas (a distância soma entre os trechos); cada carimbo põe `density` objetos uniformes por área no disco de raio `radius`. Sem snap.
- `choice` em `0..choices`; sem rotação ao acaso, 0 (as posições não mudam ao ligar ou desligar). `choices` 0 ou traço vazio → vazio. Teto `MAX_SCATTER_PER_STROKE` = 500.
- Determinístico (SplitMix64 próprio): a semente vem de quem chama. Estender o traço só acrescenta no fim da lista, então a prévia do arraste é igual ao que se cria ao soltar, com a mesma semente e o mesmo pincel.

## Comandos

`src/commands/object_commands.rs` (testes em `object_commands/tests.rs`), só na camada de Objetos.

| Comando | Faz | Inverso |
| ------- | --- | ------- |
| `AddObjects { layer, objects }` | põe no topo, na ordem da lista | `RemoveObjects` |
| `RemoveObjects { layer, ids }` | tira (ids em qualquer ordem) | `RestoreObjects` |
| `RestoreObjects { layer, objects: Vec<(usize, PlacedObject)> }` | insere em ordem crescente de índice | `RemoveObjects` |
| `ArrangeObjects { layer, order: Vec<(usize, ObjectId)> }` | muda a ordem de desenho: cada id vai à posição pedida | `ArrangeObjects` com as posições de antes |
| `ReplaceObjects { layer, objects }` | troca por id, mantendo a ordem | `ReplaceObjects` com os de antes |

- Ordem de conferência: camada (`LayerNotFound`) → tipo (`WrongLayerKind { expected: "objects" }`) → trava (`LayerLocked`, inversos incluídos) → ids (`ObjectNotFound`; `DuplicateId` para id repetido na lista ou no documento) → posições (`IndexOutOfRange`; no `ArrangeObjects`, `ObjectPositionOutOfRange` para posição repetida ou fora da camada). Recusado, o documento não muda.
- `AddLayer` também recusa (`DuplicateId`) camada que traz id de objeto, de luz ou de área já usado.

## Tinta e grupo (schema 11)

- `Tint { color, strength }` (`document/tint.rs`): multiplica cada canal por `1 − s + s × cor/255`, arredonda, e não toca a transparência. `TintStrength` em `0.01..=1.0` (`tint strength must be 0.01..=1.0, got <v>`); sem tinta é `None`, nunca 0. Render e viewport usam `factors()`/`apply` daqui, sem outra conta.
- `GroupId` (`document/ids.rs`): grupo sem árvore; os membros levam o mesmo id. Em `PlacedObject` é o campo público `group`; em `AreaFill` e `Wall`, `group()`/`with_group`.
- JSON: `"tint":{"color":"#4a7fd0","strength":0.6}` e `"group":"<uuid>"`, escritos só quando existem.
