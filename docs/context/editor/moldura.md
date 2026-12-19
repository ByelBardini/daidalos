# Ferramentas, moldura e rota `/maps/:id`

As ferramentas (`app/src/editor/tool.rs`), a moldura da tela (`app/src/editor/frame/` + `app/src/routes/editor.rs`) e a rota que abre o mapa (`app/src/routes/editor/open_map.rs`). Hub: [`../editor.md`](../editor.md). Props e HTML dos componentes da moldura: [`../app/interface-moldura.md`](../app/interface-moldura.md).

## Ferramentas (`app/src/editor/tool.rs`)

`EditorTool` (padrão `Select`), na ordem da barra, com um separador antes do Pincel, do Retângulo, da Parede, do Objeto, da Luz e da Nota (`starts_group()`): Selecionar, Mão | **Pincel (B)**, **Célula (C)** e **Borracha (E)** (`EditorTool::{Brush, PaintCell, Eraser}`, ícones `TextureBrush`, `PaintCell` e `Eraser`, só em camada de Chão; [`pintura.md`](pintura.md)) | Retângulo, Elipse, Polígono | **Parede (W)** e **Porta/Janela (D)** (`EditorTool::{Wall, OpeningTool}`, ícones `Wall` e `Door`; gestos em [`paredes.md`](paredes.md)) | **Objeto (O)** (`EditorTool::ObjectTool`, ícone `Object`; [`objetos.md`](objetos.md)) e **Dispersão (S)** (`EditorTool::Scatter`, ícone `Scatter`, no mesmo grupo) | **Luz (I)** (`EditorTool::Light`, ícone `Light`, só em camada de Iluminação; [`iluminacao.md`](iluminacao.md)) e **Área de luz (A)** (`EditorTool::AreaLight`, ícone `AreaLight`, mesma camada e mesmo grupo) | **Nota (N)** (`EditorTool::Note`, ícone `Note`, só em camada de Notas; [`notas.md`](notas.md)). São 15 botões. A barra mostra só o que funciona; o preenchimento da spec entra no enum quando for feito (o ícone dele segue no `IconName`).

| Ferramenta | Atalho | Chave Fluent |
| ---------- | ------ | ------------ |
| `Select` | V | `editor-tool-select` |
| `Hand` | H | `editor-tool-hand` |
| `Brush` | B | `editor-tool-brush` |
| `PaintCell` | C | `editor-tool-cell` |
| `Eraser` | E | `editor-tool-eraser` (em "Item inteiro" o rodapé usa `editor-tool-eraser-item-hint`, por `frame::mode_hint_key`) |
| `Rectangle` | R | `editor-tool-rectangle` |
| `Ellipse` | L (o E é da borracha) | `editor-tool-ellipse` |
| `Polygon` | P | `editor-tool-polygon` |
| `Wall` | W | `editor-tool-wall` |
| `OpeningTool` | D | `editor-tool-opening` |
| `ObjectTool` | O | `editor-tool-object` |
| `Scatter` | S | `editor-tool-scatter` |
| `Light` | I | `editor-tool-light` |
| `AreaLight` | A | `editor-tool-area-light` |
| `Note` | N | `editor-tool-note` |

- `EditorTool::ALL`, `shortcut() -> Option<char>` (maiúscula), `icon()`, `name_key()`, `hint_key()` (`<chave>-hint`, a dica do rodapé), `is_shape()` (Retângulo, Elipse e Polígono: só em camada de Chão), `paint_tool() -> Option<PaintTool>` (Pincel, Célula e Borracha: também só em Chão) e `is_wall_tool()` (Parede e Porta/Janela: só em camada de Paredes); o Objeto e a Dispersão só em camada de Objetos, a Luz e a Área em Iluminação e a Nota em Notas (`LayerKind::needed_by`); a `ToolBar` desabilita as que a camada ativa recusa pela lista `unavailable` (`unavailable_tools` em `routes/editor.rs`: todas as de camada com o salvamento parado; senão as com `active_layer_block_for(tool)` ≠ `None`). O atalho de uma ferramenta desabilitada ainda a escolhe, e o rodapé diz o motivo.
- `from_shortcut(char)` sem diferença de maiúscula; `from_key_press(&Key, Modifiers)` recusa Ctrl, Alt e Meta (são de outros atalhos, Ctrl+Z desfaz) e aceita Shift.
- Retângulo, Elipse e Polígono: [`desenho.md`](desenho.md). Selecionar: [`selecao.md`](selecao.md). Mão: o botão esquerdo arrasta a vista ([`viewport.md`](viewport.md)).

## Moldura (`app/src/editor/frame/` + `app/src/routes/editor.rs`)

- `EditorScreen` (em `routes/editor.rs`, reexportado por `routes`) é a grade `52px 1fr 272px` × `48px 1fr auto 32px`: `TitleBar` e `StatusBar` ocupam a linha inteira; a linha `auto` é da faixa da exportação (`ExportStrip`, nas colunas 2 e 3, porque a `ToolBar` ocupa as duas linhas do meio e não encolhe; sem exportação a linha some) ([`exportacao.md`](exportacao.md)); no meio, `ToolBar`, o viewport (`main.editor-viewport` com o SVG do mapa) e `SidePanels`. Props (todas com padrão): `path: Vec<TitleCrumb>` (vai para a `TitleBar`), `document: Option<MapDocument>` (vira o `Signal<Option<MapEditing>>` da tela, refeito quando o documento recebido muda; fundo, grid e camadas saem dele; sem ele, `GridSettings::default()` e `MAP_BACKGROUND_DEFAULT`), `overlay: Option<Element>` (toma o lugar do SVG dentro do `main`, num `div.editor-state` centralizado) e `save: Option<MapSaveLink>` (o autosave, [`salvamento.md`](salvamento.md)). A `EditorRoute` a monta; a cena de carga abre direto nela, sem props.
- A `EditorScreen` é uma casca: abre o mapa (`use_opened_map`, `use_map_saving`) e monta a `EditorFrame` privada (`path`, `editing: Signal<Option<MapEditing>>`, `overlay`, `saving: Option<MapSaving>`), onde mora a moldura. Mudança da tela entra na `EditorFrame`; os testes a montam com o histórico pronto; subcomponente que precisa do estado recebe o `editing` por prop.
- Onde mora cada parte da tela: `routes/editor.rs` a `EditorScreen`, a `EditorFrame`, o teclado e os hooks da moldura (`use_title_bar_history`), os `mod` e os `pub use` (`EditorRoute`, `MapSaveLink`); `routes/editor/layer_events.rs` o painel Camadas ligado à tela; `routes/editor/style_dock.rs` as barras de estilo (a dos objetos selecionados em `style_dock/objects.rs`); `routes/editor/lighting_events.rs` o painel de iluminação ligado à tela; `routes/editor/paint_events.rs` as teclas, a barra e a dica da pintura ([`pintura.md`](pintura.md)); `routes/editor/grid_events.rs` o grid do rodapé e o `#` ([`grid.md`](grid.md)); `routes/editor/status_hint.rs` a dica do rodapé (camada bloqueada, salvamento parado, seleção); `routes/editor/view_state.rs` o `MapLook`, o `ViewState` e os auxiliares (`start_camera`, `empty_viewport`, `warn_on_error`, `pointer_at`); `routes/editor/viewport_pane.rs` o `ViewportPane` privado com os ouvintes do `main` (traço e seleção) e, em `viewport_pane/`, um arquivo por gesto (`drawing`, `selection`, `wall_gesture`, `vertex_gesture`, `opening_gesture`, `object_gesture`, `scatter_gesture`, `paint_gesture`, `light_gesture`, `area_gesture`, `light_selection`, `note_gesture`); `routes/editor/export_events.rs` o diálogo de exportar ligado à tela; `routes/editor/autosave.rs` e `save_notice.rs` o salvamento; `routes/editor/stress.rs` o `StressState`, `stress_scene_for` e `use_scene_mode`; `routes/editor/tests.rs` + `tests/` os testes da tela. Itens dos submódulos são `pub(super)`.
- Estado: `Signal<EditorTool>` da ferramenta ativa e `Signal<bool>` do tooltip aberto. Clique escolhe a ferramenta e fecha o tooltip; o atalho escolhe e abre o tooltip da ativa (nome + `kbd` do atalho); qualquer outra tecla o fecha.
- Teclado: a moldura (`div.editor-frame`, `tabindex="-1"`) pega o foco no `onmounted` e em qualquer clique dentro dela, e o `onkeydown` dela recebe as teclas que sobem dos botões. Ordem do `onkeydown`: exportação (Ctrl+E; com o diálogo aberto, todas as teclas, [`exportacao.md`](exportacao.md)) → `#` do grid ([`grid.md`](grid.md)) → navegação → teclas da pintura (`[`, `]`, Esc e Ctrl+Z/Y no meio do traço) → desfazer/refazer → Esc do arraste da dispersão → teclas da seleção → teclas da barra dos objetos selecionados → X/Y do próximo objeto → teclas do traço → espaço → troca de ferramenta. Campos de texto e ranges dos painéis param a propagação. Tab percorre as ferramentas com o foco em ouro.
- Ctrl+G e Ctrl+Shift+G: `group_events.rs`, chamado depois do `clipboard_events`; o mesmo arquivo monta o botão de grupo das barras ([`selecao.md`](selecao.md)).
- Ctrl+C, X, V e D: `clipboard_events.rs`, chamado no `onkeydown` antes das teclas da seleção; qualquer tecla ou clique na moldura tira a recusa dele do rodapé ([`area-de-transferencia.md`](area-de-transferencia.md)).
- Janela baixa: com `max-height: 760px` o botão de ferramenta encolhe de 44 para 32 px e o separador passa a `margin: 2px 10px` (`theme.css`), porque as 15 não cabem na janela mínima (1024 × 640); rolar a barra cortaria os tooltips.
- Painéis da direita: Camadas, "Iluminação do mapa" ([`iluminacao.md`](iluminacao.md)) e, nas ferramentas Objeto e Dispersão, o painel Objetos abaixo ([`objetos.md`](objetos.md)). O estilo da forma (próxima e seleção) mora na barra flutuante no topo do viewport ([`desenho.md`](desenho.md)). O grid não tem painel: é o botão "grid" do rodapé ([`grid.md`](grid.md)).
- Caminho na barra: `TitleBar { path: Vec<TitleCrumb { label, on_select: Option<EventHandler<()>> }> }`. O último nível é o mapa (`span.title-bar__map`); os outros, `span.title-bar__library` com um `a href="#"` quando têm `on_select` (o clique faz `prevent_default` e chama o handler). Sem `path`, "Biblioteca / Mapa sem nome".
- "Exportar": `TitleBar { export: Option<EventHandler<()>> }` desenha o botão depois do estado do salvamento (rótulo "Exportar (Ctrl+E)"); sem handler (mapa não aberto, ou sem `ExportDriver` no contexto) fica desabilitado.
- Janela sem moldura: a `TitleBar` leva a área de arrastar (`WindowDragRegion`, depois do caminho) e os controles da janela (`WindowControls`, colados à direita depois de desfazer/refazer e do "Exportar"), ver [`../app/interface.md`](../app/interface.md). Não há conta nem "Sair".

## Rota `/maps/:id` (`app/src/routes/editor/open_map.rs`, `daidalos_app::routes::EditorRoute`)

- `EditorRoute { id }` lê o mapa (`LibraryRepository::get_map`) por um `use_resource` (reativo ao `id`) com o `Arc<dyn LibraryRepository>` do contexto. A tela edita o documento recebido e o salva sozinha: [`salvamento.md`](salvamento.md).
- Estados: lendo → `overlay` "Abrindo o mapa…" (`p.library-state__text`, `role="status"`); pronto → `document` do `MapResponse`; `NotFound` (apagado ou na lixeira) → "Este mapa não está mais aqui" / "Ele foi apagado ou movido para a lixeira." / "Voltar à biblioteca" (`SecondaryButton`, abre a raiz); outra falha → "Não deu para abrir este mapa neste computador." em `FormMessage` de erro com "Tentar de novo" (`restart` do recurso).
- Caminho: `folder_path` da `LibraryView` do contexto (as pastas já lidas pela biblioteca) até a pasta do mapa, mais o nome. Antes da resposta, a pasta e o nome vêm do mapa na lista da vista; sem ele, o último nível diz "Abrindo…" (erro: "Mapa indisponível"); no `NotFound`, "Mapa não encontrado" e só a "Biblioteca". Clique num nível → `driver.open(lugar)` por `spawn_forever` (a tarefa sobrevive ao editor desmontar) + `navigator().push(Route::Library {})`.
- Textos no `editor.ftl` (`editor-map-*`, `editor-crumb-*`, `editor-back-to-library`); `.editor-state` no `theme.css`.

## Testes

- `cargo test -p daidalos-app editor::tool` (testes em `editor/tool/tests.rs`): atalhos, modificadores e as chaves do `editor.ftl` de cada ferramenta (sem UI).
- `cargo test -p daidalos-app editor::frame` e `routes::editor`: os componentes por `dioxus-ssr` com o `Translator` posto por `provide_root_context` (botão pressionado, separadores, tooltip, desabilitados, grid formatado, dica, ordem das partes).
