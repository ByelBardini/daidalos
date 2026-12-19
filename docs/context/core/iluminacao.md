# core — iluminação

A iluminação no core: os valores que o documento guarda (schema 7), os comandos, as sombras e a cena de luz. Hub: [`../core.md`](../core.md). No app: [`../editor/iluminacao.md`](../editor/iluminacao.md).

| Arquivo | Tipos públicos (todos reexportados em `document`) |
| ------- | ------------------------------------------------- |
| `src/document/lighting.rs` (testes em `lighting/tests.rs`) | `LightSource { color, intensity, radius, softness }` (`DEFAULT`), `Ambient { color, darkness }`, `LightingSettings { enabled, ambient }`, `PointLight { id, position, source }`, `LightArea { id, geometry: ShapeGeometry, effect }`, `AreaEffect::{Ambient(Ambient), MagicDarkness, Light(LightSource)}` |
| `src/document/lighting/values.rs` | `LightRadius`, `LightIntensity`, `LightSoftness`, `Darkness` (`new`, `get`), `LightingError::{RadiusOutOfRange, IntensityOutOfRange, SoftnessOutOfRange, DarknessOutOfRange}`; gerados por uma macro privada |
| `src/document/ids.rs` | `LightId`, `AreaId` |

Os campos das structs são públicos: cada um já é válido pelo próprio tipo.

## Faixas

| Valor | Faixa (com os limites; `NaN` recusado) |
| ----- | -------------------------------------- |
| `LightRadius` | `0.5..=40` células |
| `LightIntensity` | `0.05..=1` |
| `LightSoftness` | `0..=1` |
| `Darkness` | `0..=1` |

## Significado

- Luz: força cheia até `radius × (1 − softness)`, caindo linear até 0 em `radius`.
- Área com efeito "Luz": a mesma fonte, com a distância contada a partir do contorno (dentro da forma a força é cheia) e a sombra das paredes. A borda da queda é um desfoque, não a rampa linear do ponto.
- Ambiente: multiplicador do mapa = branco × (1 − `darkness`) + `color` × `darkness`.

## Padrões

- `LightingSettings::default()`: desligada, `Ambient::default()` = `#1b2440` com escuridão 0,7.
- `LightSource::DEFAULT` (a da ferramenta Luz): `#ffd9a0`, intensidade 0,9, raio 4, suavidade 0,5.

## JSON

Desconhecido é recusado em todos.

- Fonte: `{"color":"#ffd9a0","intensity":0.9,"radius":4.0,"softness":0.5}`
- Configuração: `{"enabled":false,"ambient":{"color":"#1b2440","darkness":0.7}}`
- Efeito: `{"kind":"ambient","color":"#6b3f2a","darkness":0.45}`, `{"kind":"magic_darkness"}` ou `{"kind":"light","color":"#ffd9a0","intensity":0.9,"radius":4.0,"softness":0.5}` (sem `radius`, vale o padrão). Passa pela cópia privada `AreaEffectRepr`: variante unitária marcada por `kind` aceitaria campo extra.

## No documento

- `MapDocument::lighting() -> LightingSettings` (`pub(crate)` `set_lighting`, para o comando). O ambiente é **um só, do mapa**; a camada não tem ambiente.
- `LayerContent::Lighting { lights: Vec<PointLight>, areas: Vec<LightArea> }`; o mapa novo nasce com uma, "Iluminação" (`LayerId::FOURTH`), por cima. Mapa antigo não ganha camada.
- `PlacedObject::{light, blocks_light}` (ver [`objetos.md`](objetos.md)).
- Id de luz e de área é único no documento; `AddLayer` recusa (`DuplicateId`) camada que traz um já usado.
- Os comandos de forma, parede e objeto recusam a camada de Iluminação com `WrongLayerKind`.

## Comandos (`src/commands/lighting_commands.rs`)

| `EditCommand` | Inverso |
| ------------- | ------- |
| `SetLighting { settings }` | `SetLighting` com a de antes (não depende de camada nem de trava) |
| `AddLights { layer, lights }` · `AddAreas { layer, areas }` | `RemoveLights` · `RemoveAreas` |
| `RemoveLights { layer, ids }` · `RemoveAreas { layer, ids }` | `RestoreLights` · `RestoreAreas` |
| `RestoreLights { layer, lights: Vec<(usize, PointLight)> }` · `RestoreAreas` | `RemoveLights` · `RemoveAreas` |
| `ReplaceLights { layer, lights }` · `ReplaceAreas { layer, areas }` | o mesmo comando com os de antes |

- Add põe no topo, na ordem da lista; Replace troca por id e mantém a ordem; Restore recebe os índices em ordem crescente.
- Recusas, sem mudar nada: `LayerNotFound`, `WrongLayerKind { expected: "lighting" }`, `LayerLocked`, `LightNotFound`, `AreaNotFound`, `DuplicateId` (na lista ou em qualquer camada), `IndexOutOfRange`.
- As quatro operações de luz e de área são uma só implementação genérica sobre o trait privado `LightingItem`.

## Sombras (`src/lighting/`)

| Arquivo | Público (em `daidalos_core::lighting`) |
| ------- | -------------------------------------- |
| `blockers.rs` | `LightBlockers::from_document(&MapDocument)` (uma vez por documento, vale para todas as luzes) |
| `visibility.rs` (testes em `visibility/tests.rs`) | `visibility_polygon(origin, radius: LightRadius, &LightBlockers) -> Vec<WorldPoint>` |
| `nudge.rs` | `nudge_off_walls(position, toward, &MapDocument) -> WorldPoint` |
| `emitters.rs` | privado: os pontos de onde sai a luz de uma área |

- Barram: paredes (porta fechada inclusive; o vão de janela e o de porta aberta deixam passar, e a folha aberta não barra) e as caixas giradas dos objetos com `blocks_light`, tudo de camada visível. A espessura da parede não conta: vale a linha.
- O polígono cabe no quadrado `origin ± radius`, com vértices em ordem angular; a queda circular é de quem desenha.
- Ignorados: a caixa que contém a origem (a do próprio objeto aceso) e o segmento que passa pela origem (a luz na linha ilumina os dois lados).
- Encosto: a menos de 0,15 célula da linha (e ao lado do segmento, não além da ponta), vai a 0,15 do lado de `toward`; `toward` na linha deixa como está. Num canto, sai das duas paredes.

Armadilha: não dê folga nas pontas do segmento ao lançar o raio; maior que o passo angular, ela engole o raio rente ao vértice e a sombra vaza.

## Cena de luz (`src/lighting/scene.rs`, testes em `scene/tests.rs`)

`light_scene(&MapDocument) -> Option<LightScene>` é a **única regra do que se ilumina**, para o editor e para o arquivo ([`render.md`](render.md)); `None` com a iluminação desligada. Quem desenha não relê o documento para decidir luz.

| Tipo (em `daidalos_core::lighting`) | Campos |
| ----------------------------------- | ------ |
| `LightScene` | `base: Color`, `areas: Vec<SceneArea>`, `lights: Vec<SceneLight>`, `glows: Vec<SceneGlow>`, `darkness: Vec<SceneDarkness>` |
| `SceneArea` | `geometry: ShapeGeometry`, `color: Color`, `strength: Opacity` |
| `SceneLight` | `position: WorldPoint`, `color`, `radius: LightRadius`, `softness: LightSoftness`, `strength: Opacity`, `polygon: Vec<WorldPoint>` |
| `SceneGlow` (área com efeito "Luz") | `geometry: ShapeGeometry`, `color`, `radius: LightRadius`, `softness: LightSoftness`, `strength: Opacity`, `reach: Vec<Vec<WorldPoint>>` |
| `SceneDarkness` | `geometry: ShapeGeometry`, `strength: Opacity` |

- Composição, nesta ordem: `base` → `areas` (de baixo para cima, cobrindo) → `lights` e `glows` somadas em *screen* → `darkness`. O resultado multiplica o mapa.
- `base` e `SceneArea::color` já são o multiplicador pronto (a fórmula de "Significado", canal a canal, arredondada).
- `SceneGlow::reach` é um polígono de visibilidade por ponto emissor; a luz só aparece dentro da união deles (é a sombra). Quem desenha recorta por ela.
- Os pontos emissores são uma grade de 1 a 36 dentro da forma, recuados 0,15 célula da caixa: área desenhada rente à parede não pode emitir de cima dela, porque o segmento que passa pela origem é ignorado e a luz vazaria para o outro lado.
- `SceneLight::strength` e `SceneGlow::strength` são a intensidade × opacidade da camada de Iluminação; em objeto aceso é só a intensidade (a opacidade da camada de Objetos não muda a luz) e a posição é o centro dele.
- Camada oculta não contribui; camada de Iluminação com opacidade 0 fica de fora.
