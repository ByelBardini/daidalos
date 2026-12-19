# Área de transferência

`app/src/editor/clipboard.rs` (+ `clipboard/copy.rs`, `paste.rs`, `paste/{items,offset}.rs`, `regroup.rs`): copiar, recortar e colar a seleção como dados e um `EditCommand`, sem UI. A tela liga os atalhos em `app/src/routes/editor/clipboard_events.rs`.

## Tipos

- `Clipboard` (`Default` = `Empty`): `Objects`, `Shapes`, `Walls` (com as aberturas), `Opening { kind, width, sprite, open, flip_x, flip_y }`, `Lighting { lights, areas }`, `Note`. Só na memória do app.
- `copy(&MapEditing) -> Result<Option<Clipboard>, CopyRefusal>`: `None` sem seleção (quem chama mantém o que tinha). Paredes selecionadas levam as próprias aberturas e ignoram as soltas de outras; uma abertura sem parede vira `Opening`; várias → `CopyRefusal::ManyOpenings`. Itens na ordem de desenho.
- `cut(&MapEditing) -> Result<Option<(Clipboard, EditCommand)>, CopyRefusal>`: o mesmo e o comando que apaga **só o copiado**.
- `paste(&Clipboard, &MapEditing, Placement, &dyn IdSource) -> Result<Paste, PasteRefusal>`; `Paste::apply(&mut MapEditing)` ativa a camada, executa o passo e seleciona os colados.

## Regras da colagem

- Camada: a ativa, se for do tipo, visível e destravada; senão a mais alta que sirva; senão `NoLayer(LayerKind)`.
- `Placement::Centered { at, snap }`: o centro da caixa do conjunto vai a `at` (paredes pelos pontos, sem a espessura); com `snap`, o **deslocamento** é arredondado a meia célula, não cada item. `Placement::Offset(dx, dy)` é o Ctrl+D.
- Ids novos para tudo, inclusive aberturas. A porta ou janela sozinha mantém desenho, porta aberta e espelhos. Formas levam os recortes; objetos mantêm giro, escala, espelho, luz, bloqueio e tinta.
- Um item fora do mundo recusa tudo (`OutOfWorld`). Sempre um passo de undo (`Batch` quando são vários comandos).
- Abertura sozinha: `opening_placing::place_width`, a mesma busca de segmento da ferramenta, centrada no ponto e deslizada para não sair dele; com `snap`, o começo vai a meia célula e a largura não muda. Sem parede (ou com `Offset`) → `NoWall`; não cabe ou cai sobre outra → `NoRoom`. `Clipboard::Empty` → `Nothing`.

## Grupos

`regrouped` (usada pela colagem e pelo `ObjectAction::Duplicate`): membros de um grupo copiados juntos (2+) ganham um `GroupId` novo em comum; membro copiado sozinho sai sem grupo.

## Na tela (Ctrl+C, X, V, D)

- `use_clipboard(&ClipboardTargets)`: o `Signal<Clipboard>` do contexto (posto pelo `App` em `main.rs`, sobrevive à troca de mapa); sem ele (testes, mockup), um local.
- Ctrl, sem Alt nem Meta, letra em qualquer caixa. `takes_key` roda no `onkeydown` da moldura antes das teclas da seleção; `prevent_default` só quando usa a tecla, menos no Ctrl+D (abriria os favoritos do WebView2). Campos de texto param a propagação: Ctrl+C neles copia o texto.
- Salvamento parado: só o Ctrl+C age.
- Ctrl+V: `Centered` no ponto sob o cursor (`ViewState::paste_point`; com o cursor fora do viewport, o centro da vista), snap do rodapé. A ferramenta vira Selecionar; a nota atravessa a troca por `NoteLink::keep_through_the_tool_switch`. `Nothing` não avisa.
- Ctrl+D: formas, paredes e notas por `paste(copy(..), Offset(0.5, 0.5))`, sem tocar no `Signal`; objetos, luzes e áreas seguem na barra da seleção. Porta ou janela sozinha não duplica.
- Recusas (`editor-paste-*`, `editor-copy-many-openings`) no rodapé, com destaque, até a próxima tecla ou clique.
