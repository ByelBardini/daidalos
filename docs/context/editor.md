# editor

Hub do editor de mapas no app (`app/src/editor/`): a câmera, as ferramentas, a moldura, o viewport SVG (grid, pan e zoom), o estado de edição (documento, histórico, camada ativa, seleção), o desenho das formas e das paredes (com portas e janelas), a pintura do chão (pincel, célula, borracha), os objetos (com tags e conjuntos da Dispersão), o minimapa, a iluminação, a seleção (com grupos), a área de transferência e o autosave. A tela que junta tudo é `app/src/routes/editor.rs` (rota `/maps/:id`); os componentes da moldura (props e HTML) estão em [`app/interface-moldura.md`](app/interface-moldura.md). Composição do app, tema e i18n: [`app.md`](app.md). Valores do mundo, formas, documento e comandos: [`core.md`](core.md).

> **Detalhe por assunto em [`editor/`](editor/) — abra só o arquivo da tarefa.** Este hub guarda as regras que valem para o editor inteiro.

| Assunto | Arquivo |
| ------- | ------- |
| `Camera` (mundo ↔ tela, pan, zoom, `fit`, `centered_on`), a conta do minimapa (`MinimapFrame`) e a navegação pelo teclado e pelo rodapé | [`camera.md`](editor/camera.md) |
| `EditorTool` e atalhos, a moldura (`EditorScreen`/`EditorFrame`, teclado, barra de título, onde mora cada parte), o minimapa na tela (M) e a rota `/maps/:id` | [`moldura.md`](editor/moldura.md) |
| `Viewport` (fundo, camadas, grid, culling) e o gesto de pan e zoom | [`viewport.md`](editor/viewport.md) |
| Grid: botão do rodapé, popover, prévia do arraste, `SetGrid` e o atalho `#` | [`grid.md`](editor/grid.md) |
| Paredes, portas e janelas: ferramentas, seleção, vértices, edição da abertura e o SVG | [`paredes.md`](editor/paredes.md) |
| `MapEditing` (histórico, revisão, camada ativa, seleção, bloqueio), Ctrl+Z/Y e o painel Camadas | [`edicao.md`](editor/edicao.md) |
| Retângulo, Elipse e Polígono: snap XOR Alt, prévia, barra de estilo, seletor de cor e aba Textura (com os kits) | [`desenho.md`](editor/desenho.md) |
| Selecionar (formas e paredes): clique, Shift, caixa, mover, alças, Del, estilo da seleção; grupos (também de objetos), Ctrl+G e os botões Agrupar/Desagrupar | [`selecao.md`](editor/selecao.md) |
| Copiar, recortar, colar e duplicar a seleção (`clipboard.rs`): o que entra, camada de destino, ponto, ids e grupos | [`area-de-transferencia.md`](editor/area-de-transferencia.md) |
| Pincel, Pintar célula e Borracha: valores das barras, `[` e `]` e os gestos puros | [`pintura.md`](editor/pintura.md) |
| Ferramenta Objeto (próximo objeto, prévia, painel com os kits e as tags, roda, X/Y), a Dispersão e os conjuntos salvos, a Selecionar na camada de Objetos e a tinta | [`objetos.md`](editor/objetos.md) |
| Iluminação: painel e camada, luz no viewport, ferramentas Luz (I) e Área de luz (A), seleção de luzes e áreas | [`iluminacao.md`](editor/iluminacao.md) |
| Notas do mestre: ferramenta Nota (N), pino selecionado, arrastar e apagar, a Selecionar na camada de Notas, o cartão da nota e o rascunho do texto | [`notas.md`](editor/notas.md) |
| Autosave: `MapAutosave`, `MapSaveDriver`, avisos, só leitura, guarda da saída e a recarga quando o banco muda por fora (MCP) | [`salvamento.md`](editor/salvamento.md) |
| Exportar em imagem: botão e Ctrl+E, opções e memória (`export_options.rs`), o diálogo `ExportDialog` e a faixa | [`exportacao.md`](editor/exportacao.md) |
| Cena de carga `--stress-scene` e o medidor de fps | [`cena-de-carga.md`](editor/cena-de-carga.md) |
| Spike do SVG: protocolo, números e decisão (o SVG fica) | [`spike-svg.md`](editor/spike-svg.md) |
| Armadilhas do editor inteiro (foco, coordenadas, SSR, build) | [`armadilhas.md`](editor/armadilhas.md) |

## Regras

- A conta mundo ↔ tela mora **só** em `app/src/editor/camera.rs`. Viewport, ferramentas e painéis pedem a conversão à `Camera`; nunca multiplicam por pixels por célula por conta própria.
- O mundo é medido em células (unidade do mundo = 1 célula); a tela, em pixels a partir do canto superior esquerdo do viewport.
- Zoom: `PixelsPerCell` do core, faixa **10..=400** px por célula; **100 % = 70 px** (`PixelsPerCell::DEFAULT`).
- O desenho do mapa sai sempre do documento (`MapEditing::document()`); a edição passa só por `EditCommand` do core via `MapEditing::execute`, então tudo entra no undo/redo e sobe a `revision()` que o autosave vigia. Nunca mexa no `MapDocument` direto.
- Ids de camada, forma, parede, abertura, objeto, luz, área, nota e grupo vêm do `Arc<dyn IdSource>` do contexto (`UuidV7IdSource`, posto pelo `main.rs`; nos testes, `SequentialIdSource`); sem ele, criar camada ou forma só loga.
- Lógica do editor nasce pura (sem UI) em `app/src/editor/` e é testada sem Dioxus; `routes/editor/` só liga sinais, eventos e componentes. Itens dos submódulos de `routes/editor/` são `pub(super)`.
- **Ferramentas por tipo de camada** (`LayerKind::needed_by`): cada ferramenta de desenho vale num tipo só; a Selecionar, a Mão e a **Borracha** valem em todos (a Borracha apaga o que a camada ativa guarda, ver [`pintura.md`](editor/pintura.md)).
- Camada ativa travada, oculta ou ausente, ou salvamento parado: as ferramentas de forma, de pintura, de parede, de objeto, de luz e de nota (e a Borracha) ficam desabilitadas, a seleção é limpa e o rodapé mostra o motivo.
- **Shift+roda muda o tamanho** de toda ferramenta com tamanho que pode agir, sem zoom (para cima aumenta; com Ctrl a roda é do zoom): Pincel, Célula e Borracha (o passo de `[` e `]`), Dispersão, Luz e Área de luz com efeito "Luz" (raio ±0,5; o da luz em 0,5..=40). A rotina é `SizeStep::from_wheel` (`paint_settings.rs`) + `SizedTools` (`routes/editor/viewport_pane.rs`): ferramenta nova com tamanho entra ali. A roda sobre a barra não conta; a Objeto gira com Shift+roda; a Selecionar não muda o tamanho de nada. Testes em `routes::editor::tests::size_wheel`.
