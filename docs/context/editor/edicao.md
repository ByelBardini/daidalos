# Estado de edição e painel Camadas

O mapa em edição (`app/src/editor/map_editing.rs` + `history_keys.rs`): documento, histórico, camada ativa e seleção; e o painel Camadas (`app/src/editor/frame/layers_panel.rs`). Hub: [`../editor.md`](../editor.md). Comandos e `History` do core: [`../core.md`](../core.md).

## Estado de edição (`app/src/editor/map_editing.rs` + `history_keys.rs`)

O mapa em edição, puro (sem UI): as telas só chamam. Toda mudança do documento passa pelo `History` do core (`HISTORY_LIMIT` = 200), nunca direto.

- `MapEditing::new(document)`: ativa = a camada de **cima** (a última de `layers()`, a última desenhada); sem camada, `None`. Seleção vazia, `revision() = 0`. Leitura: `document()`, `active_layer() -> Option<LayerId>`, `selection() -> &[ShapeId]`, `revision() -> u64`, `can_undo()`, `can_redo()`.
- `execute(EditCommand) -> Result<(), CommandError>`, `undo()`/`redo() -> Result<bool, CommandError>` (`Ok(false)` sem passo). Cada mudança que aconteceu sobe a revisão em 1 (o autosave vigia); recusa (`Err`) ou `Ok(false)` não mudam nada.
- Depois de cada mudança: camada ativa que sumiu → a de **baixo** da posição que tinha; se era a primeira (índice 0), a que ficou nesse índice (a de cima); sem camada, `None`. Com ativa `None` e camada de volta (undo do `RemoveLayer` da única), a de cima assume. Ativa que continua existindo **não muda sozinha** (undo de um `RemoveLayer` traz a camada de volta sem ativá-la). Ids da seleção que não são mais formas da camada ativa saem.
- `set_active_layer(id)` limpa a seleção; id inexistente é ignorado (nada muda). `select(Vec<ShapeId>)` troca a seleção pelos ids que são formas da camada ativa, sem repetidos, na ordem pedida. `clear_selection()`.
- `active_layer_block() -> Option<LayerBlock>`: `NoLayer` (sem camada ativa), `Locked { name: LayerName }`, `Hidden { name }`; travada vence oculta; `None` = dá para desenhar e selecionar. Os textos ("Crie uma camada para desenhar.", "A camada “…” está travada…", "…oculta…") são do `editor.ftl`.
- `history_action(&Key, Modifiers) -> Option<HistoryAction::{Undo, Redo}>`: só com Ctrl e sem Alt/Meta; a letra em qualquer caixa (com Shift o `Key` chega "Z"). Ctrl+Z → `Undo`; Ctrl+Shift+Z e Ctrl+Y → `Redo`.
- Na tela (`routes/editor.rs`): o `onkeydown` da moldura testa `history_action` depois da navegação e antes da seleção (`prevent_default`); a `TitleBar` recebe `TitleBarHistory` com `can_undo`/`can_redo`; recusa do core vai ao log. `active_layer_block()` → `ToolBar { shapes_disabled }` e o texto do motivo no rodapé (`StatusBar { hint }`, `editor-layer-blocked-none`/`-locked`/`-hidden`, `$name`), para toda ferramenta. Salvamento parado também desliga desfazer/refazer ([`salvamento.md`](salvamento.md)).

## Painel Camadas (`app/src/editor/frame/layers_panel.rs`)

- `LayersPanel { layers: Vec<LayerRow { id, name, visible, locked }>, active: Option<LayerId>, opacity: Option<u8>, on_event: Option<EventHandler<LayersPanelEvent>> }`: `layers` **de cima para baixo** (o inverso de `document.layers()`); `opacity` 0–100 da ativa; sem `on_event` (sem documento ou salvamento parado) o "+" fica desabilitado. Só emite eventos; quem monta traduz em comando.
- `LayersPanelEvent::{Activate(id), Create, Delete(id), Rename(id, LayerName), Move { id, to_index }, SetVisible(id, bool), SetLocked(id, bool), SetOpacity(id, Opacity)}`. Clique no nome → `Activate`; olho/cadeado → o inverso do estado; `Trash` do título apaga a ativa (sem confirmação: o undo desfaz; some sem camadas); duplo clique abre o campo (`#layer-name-field`, texto selecionado por `document::eval`): Enter ou blur confirmam por `LayerName` (inválido ou igual → sem evento), Esc desiste, as teclas não sobem para a moldura. Arrastar (eventos HTML, `draggable` fora da renomeação) e soltar sobre outra linha → `Move` com `drop_index(to_row, count)` (linha de cima → índice do documento); soltar na própria linha não emite. A opacidade é `input[type=range].slider` (`--slider-fill` pinta a trilha): o número acompanha o `input`, o evento sai no `change` (soltar); as setas no range não sobem para a moldura.
- A lista é `ul` com `aria-label`, não `listbox`: as linhas têm botões dentro, o que um `option` não pode ter.
- `next_layer_name(base, taken) -> String`: "Camada <n>" com o menor `n` ≥ 2 livre; a base vem de `editor-layers-new-base`.
- Na tela (`routes/editor.rs`, `use_layer_events`): `Activate` → `set_active_layer`; `Create` → `AddLayer { Layer::floor(id da IdSource do contexto, nome), index: ativa + 1 }` (topo sem ativa) e a nova vira ativa (sem `IdSource` no contexto, só log); os outros → o `EditCommand` de mesmo nome por `MapEditing::execute`. Recusa do core vai ao log. Testes da tela em `routes/editor/tests/layers_panel.rs`.

## Testes

- `cargo test -p daidalos-app editor::map_editing` e `editor::history_keys`: camada ativa (de cima, a de baixo da que sumiu, `None`), seleção, revisão, undo/redo, recusa e o motivo do bloqueio, com `SequentialIdSource` para os ids; testes em `map_editing/tests.rs` (sem UI).
- `editor::frame::layers_panel` por `dioxus-ssr`; `routes::editor::tests::layers_panel`: a moldura cria "Camada 2" acima da ativa e Ctrl+Z a tira, ocultar passa pelo histórico, sem `IdSource` criar não muda nada.
