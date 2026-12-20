# Servidor MCP (`daidalos-app --mcp`)

`app/src/mcp/`: o próprio executável, sem janela, atende por stdio o cliente MCP instalado (Claude, ChatGPT e Codex, Gemini CLI, Cursor, VS Code) e opera a biblioteca local. SDK: `rmcp` 3.16 (só dentro de `app/src/mcp/`).

## Como a pessoa liga uma IA

Pelo item "Conectar uma IA" do painel da biblioteca ([`app/biblioteca.md`](app/biblioteca.md)): o diálogo tem o seletor "Qual IA você usa?" (abre em Claude Code) e mostra, da IA escolhida, um passo (onde colar), o trecho com o caminho do executável em execução e um botão Copiar. O app só copia; não escreve no arquivo de outro programa.

Os trechos por IA ficam em `app/src/routes/library/connect_clients.rs` (`AiClient`, puro): `ALL` (ordem do seletor), `value`/`from_value` (o `value` do `<select>`), `label_key`/`step_key` (chaves Fluent `connect-client-*`/`connect-step-*`), `snippet_for(exe)` (`None` só para `Other`) e `snippet(exe, &Translator)` (o de `Other` usa `connect-other-program`/`connect-other-argument`). Sempre stdio, com `--mcp`:

| IA (`AiClient`) | Onde a pessoa cola | Formato |
| --- | --- | --- |
| `ClaudeCode` | terminal | `claude mcp add --scope user daidalos -- "<exe>" --mcp` |
| `ClaudeDesktop` | `claude_desktop_config.json` (Configurações → Desenvolvedor) | JSON `mcpServers.daidalos` `{command, args}` |
| `ChatGptCodex` | `~\.codex\config.toml` (o ChatGPT para computador aceita os mesmos dados na tela de servidores MCP) | TOML `[mcp_servers.daidalos]`; caminho em string literal `'…'`, ou básica escapada se tiver apóstrofo |
| `GeminiCli` | `~\.gemini\settings.json` | JSON `mcpServers.daidalos` |
| `Cursor` | `~\.cursor\mcp.json` | JSON `mcpServers.daidalos` |
| `VsCode` | `mcp.json` do usuário ("MCP: Open User Configuration") | JSON `servers.daidalos` com `"type": "stdio"` |
| `Other` | onde a IA pedir | "Programa: <exe>" e "Argumento: --mcp" |

Os arquivos e chaves de cada IA vêm das docs oficiais e o teste ponta a ponta prova o esquema portátil, mas a conferência à mão em cada IA (colar o trecho, ver as 31 ferramentas, criar um mapa) ainda não foi feita.

## Como sobe

- `--mcp` (`launch_options::MCP_FLAG`): o `main` não cria janela. Liga o `tracing` no **stderr** (o stdout é só do protocolo; nada de `print`), sobe um runtime tokio multi-thread, monta os stores (os mesmos da janela, com o mesmo recurso à memória) e chama `McpPorts::local` e `mcp::run`. Na saída, `shutdown_background`: a leitura do stdin presa não segura o processo.
- Banco: `LocalDatabase::open` + `LocalLibraryRepository`, **sem** expurgo da lixeira e sem limpar miniaturas (isso é do app).
- `serve.rs`: `run` é o `serve` no stdio; `serve(ports, transporte)` aceita um duplex (testes). Espera junto o `lifetime::stop_requested`: pedida a saída, deixa as chamadas em andamento terminarem, segura as novas e sai.

## Portas (`ports.rs`)

`McpPorts`: `library`, `ids`, `clock`, `stores` (`AssetStores`: `textures`, `objects`, `kits`, `tags`, `scatter_sets`), `export_sink`, `app_dir` (`<perfil>/.daidalos`; com a biblioteca ainda só no `AppData`, o `--mcp` recusa subir com `LibraryNotMoved`: quem migra é a janela) e `export_dir` (`<Imagens>/Daidalos`, `None` sem pasta de imagens). `McpPorts::local` é o outro lugar (além dos `services/`) que usa `dirs`.

## Servidor e ferramentas

- `server.rs`: `DaidalosServer { ports, sessions, tools }`, soma um roteador por módulo e define as `instructions` (unidade = 1 célula, y para baixo, tipos de camada, fluxo catálogo → criar → editar → ver → corrigir).
- Um módulo registra ferramentas no próprio arquivo, num `#[tool_router(router = <nome>_router, vis = "pub(super)", allow_empty)] impl DaidalosServer`, com `#[tool(description = "…")]` em `async fn` que recebe `Parameters<T>` e devolve `Result<String, ToolFailure>` (ou `Result<CallToolResult, ToolFailure>` para imagem).
- Parâmetros: `Deserialize` + `JsonSchema` com `#[schemars(crate = "rmcp::schemars")]` e `#[serde(deny_unknown_fields)]`; o `///` do campo vira a descrição no schema. Convertidos para `daidalos-api`/core antes de tocar a biblioteca.
- Esquema publicado (`schema.rs`): `all_tools()` passa o roteador por `publish_portable_schemas`, que reescreve o `input_schema` (e o `output_schema`, se houver) de cada ferramenta no subconjunto que os clientes aceitam: `$ref` vira a definição no lugar (a descrição do campo vence a da definição) e `$defs`/`$schema` somem; `"type": ["x","null"]` vira `"x"`; `anyOf` de um tipo com nulo vira o tipo; `oneOf` de constantes vira `type: string` + `enum` (a descrição de cada constante vai para a do campo, "`lkmap`: …"); `oneOf` de objetos marcados vira `anyOf`; `const` vira `enum` de um valor; `format` some; array sempre tem `items`; raiz `object` sem `properties` ganha `{}`. Só a forma publicada muda: a desserialização continua a do serde (o `rmcp` não valida o argumento pelo esquema). `properties` é mapa de nomes: um campo `format` fica.
- **Ferramenta nova** não precisa de nada além do `JsonSchema` derivado; o teste ponta a ponta recusa, em qualquer profundidade, `$ref`, `$defs`, `$schema`, `oneOf`, `const`, `format`, tipo em lista ou `"null"`, array sem `items` e composição na raiz. Tipo de parâmetro recursivo não é suportado (o inline estouraria a pilha).
- Nenhum texto publicado (as `instructions`, descrições, erros) cita o Claude: o servidor serve a qualquer cliente.
- `failure.rs`: `ToolFailure` (`new`, `invalid(campo, valor, esperado)`, `library(falha, assunto)`, `at_operation(i)`) chega ao modelo como resultado `isError`; parâmetro que não desserializa também. `reply::json` monta a resposta.
- Nomes, descrições e erros em inglês (são lidos pelo modelo). **Armadilha:** o `///` de um tipo de parâmetro também chega ao modelo; alguns ainda estão em português (`FileFormat` em `export/params.rs`, `PaintSpec` em `floor/paint.rs`, `SortOrder` em `library_tools/params.rs`).

| Módulo | Ferramentas |
| ------ | ----------- |
| `library_tools` | `list_maps`, `create_map`, `update_map`, `list_folders`, `save_folder`, `list_tags`, `list_trash`, `trash_item`, `restore_item` |
| `view`, `export` | `view_map`, `export_map` |
| `edit_session` | `undo_edit` |
| `map_read` | `get_map` |
| `layers` | `edit_layers`, `edit_map_settings`, `edit_notes` |
| `catalog` | `list_catalog`, `preview_catalog` |
| `imports` | `import_texture`, `import_object`, `import_kit`, `set_object_tags`, `save_scatter_set` |
| `floor` | `paint_floor`, `erase_floor` |
| `walls` | `edit_walls`, `edit_openings` |
| `objects` | `place_objects`, `edit_objects`, `scatter_objects` |
| `lights` | `edit_lights` |

- `list_maps` sem filtro lista a raiz (como a biblioteca do app); aceita um de `folder_id`, `tag` (nome) ou `search`.
- `update_map` valida tudo, confere o mapa e a pasta, e só então grava: duplica (o resto vai para a cópia), renomeia (relê e repete até 3 vezes em conflito), move e troca as tags (cria a que falta, sem distinguir maiúsculas).
- Apagar é só lixeira: não há ferramenta que apague de vez, esvazie, apague tag ou remova kit.

## Edição do mapa (`edit_session.rs`)

Toda ferramenta que muda o documento passa por aqui; nenhuma grava direto na biblioteca.

- `self.sessions.edit(&map_id, |documento| -> Result<Vec<EditCommand>, ToolFailure>)`: lê, aplica `EditCommand::Batch` num `History` guardado por mapa e grava com o `doc_version`. Devolve `Edited { doc_version, changed }`; lista vazia não grava. Comando recusado não grava nada.
- `VersionConflict` → relê e **chama a closure de novo** (até 3 vezes), então ela zera o que captura (ids criados) a cada chamada. A closure é `FnMut + Send`.
- `Draft::of_operations(documento, &operacoes, |draft, op| …)`: aplica cada operação numa cópia (`draft.apply(comando)`, `draft.document()`), para a seguinte enxergar a anterior, e põe o índice na recusa.
- Camada travada: a recusa cita o nome e o `set_locked` (`locked_layer`). `parse_id(campo, texto)` e `layer_id(texto)` leem os ids do modelo.
- O histórico é por processo e só vale enquanto o `doc_version` do banco é o que ele gravou; mudança por fora (app, ou `update_map` que renomeia) zera. `undo_edit` desfaz uma chamada inteira.

## Ler, camadas, notas e grid (`map_read.rs`, `layers.rs`)

- `get_map`: sem `layer_id`, resumo (grid, iluminação, área, `content_bounds` do que está visível, camadas de baixo para cima com contagens); com `layer_id`, os itens como o documento os serializa, 200 por chamada (`offset`/`next_offset`). Luzes vêm antes das áreas (campo `item`); notas levam `number`.
- `edit_layers` (`add`, `rename`, `move`, `set_visible`, `set_locked`, `set_opacity`, `remove`): índice 0 é o fundo; `add` sem índice vai ao topo. Remover camada travada é recusado aqui (o core deixaria).
- `edit_map_settings`: `grid` troca só os campos dados; `export_area` marca e `clear_export_area` limpa.
- `edit_notes` (`add`, `change`, `move`, `remove`): sem `layer_id`, a primeira camada de Notas; cor padrão igual à do editor. `move` aceita `x`/`y` e `index` (a ordem, que dá o número).

## Chão, paredes e aberturas (`floor.rs`, `walls.rs`)

- Sem `layer_id`, vale a primeira camada (a de baixo) do tipo. Pontos são `[x, y]`; faixas e recusas são as do core.
- `paint_floor(items)`: `shape` = `rect`, `ellipse`, `polygon` (com `fill` e/ou `stroke {paint, width}`; sem nenhum é recusado), `brush` (`points`, `width`, `softness`, `fill`) e `cells` (`[coluna, linha]`, repetidas somem). Devolve `created`.
- Pintura (`floor/paint.rs`, também das paredes): exatamente um de `color` (`#rrggbb`) e `texture` (id do pacote ou hash do cache local), esta com `scale`, `rotation` e `offset`. A cor de reserva é a que o app usaria.
- `erase_floor(operations)`: `remove {shape_ids}` (de qualquer camada de Chão) e `cut {points, width, softness}` (`AreaFill::erased` no que o traço toca, numa camada). Devolve `removed` e `cut`.
- `edit_walls`: `add` (padrões de `WallStyle`), `change` (só os campos dados; portas e janelas ficam no mesmo segmento, e a `Wall` recusa as que não cabem) e `remove`.
- `edit_openings`: `add {x, y, kind, width, sprite, open, flip_x, flip_y}` pega a parede mais próxima a até 0,5 célula e encaixa com o `place_width` do editor (centrado no ponto, sem sair do segmento); `change` e `remove` por `opening_id` (os ids saem do `get_map`).

## Objetos, dispersão e luz (`objects.rs`, `lights.rs`)

- `place_objects`: `asset` é o id ou hash do `list_catalog`; tamanho, luz e sombra saem do catálogo (o objeto de kit vale mais que o avulso de mesmo hash). `light` mistura com a do catálogo; `{"enabled": false}` apaga.
- `edit_objects` (`move`, `rotate`, `scale`, `mirror`, `tint`, `set_light`, `set_blocks_light`, `group`, `ungroup`, `to_front`, `to_back`, `duplicate`, `remove`): vale só para os ids dados, todos de uma camada; `group` e `ungroup` levam os colegas de grupo. `rotate.by` e `scale.factor` giram e redimensionam em volta do centro comum (a conta do Selecionar); `degrees` e `scale` põem o valor em cada um.
- `scatter_objects`: o `ScatterPainting` do editor, com `objects` **ou** o nome de um `set`; a barra é presa nas faixas do `ScatterBrush`. A resposta traz a `seed` (a mesma repete o resultado).
- `edit_lights`: `enabled`, `ambient` e `operations` (`add_light`, `change_light`, `move_light`, `remove_light`, `add_area`, `change_area`, `move_area`, `remove_area`). Campo que o efeito da área não tem é recusado. Luz nova (e objeto aceso) sobre uma parede é encostada como no editor; mover não encosta.
- Sem `layer_id`, a primeira camada do tipo (de baixo para cima).

## Ver e exportar (`view.rs`, `export.rs`)

- `view_map`: `render_inspection` do core ([`core/exportacao.md`](core/exportacao.md)) com o `PackRenderAssets`; devolve o PNG em base64 e um JSON com `path`, `region`, `width`, `height` e `pixels_per_cell`. `max_side` 400..=2400 (padrão 1600); `region` em células inteiras `{x, y, columns, rows}`. A vista também é gravada em `<app_dir>/previews/<map_id>.png`, sobrescrita a cada chamada.
- `export_map`: as escolhas passam pelo `ExportForm` do diálogo do app (`export/plan.rs`), então camadas, área (a marcada, se houver), grid, limites por formato, `lkmap` e o nome "(mestre)" são os mesmos. Camada de Notas só entra com `master`; `master` com `lkmap` é recusado. Sem tokens no `.lkmap`.
- O arquivo vai para `export_dir` sem sobrescrever: `export/destination.rs` cria o nome vazio antes (" (2)", " (3)"), e ele é apagado se a exportação falhar. Grava pelo `ExportSink` (`.part` + rename). Sem pasta de imagens, erro.
- Desenho em `spawn_blocking` (`view::off_the_runtime`).

## Catálogo e importação (`catalog.rs`, `imports.rs`)

- `list_catalog(kind, theme?, tag?, kit?, query?)`: `textures` (pacote e kits; a avulsa não é listada, como no app), `objects` (set, importados e kits, com tamanho em células e tags que valem), `openings` (os 7 sprites) e `scatter_sets`. Item do pacote tem `id`, os outros `hash`. Filtro que o `kind` não tem é recusado; `theme` só devolve o set.
- `preview_catalog(ids)`: 1 a 120 ids, hashes ou sprites numa folha (`render_contact_sheet`), com os rótulos em texto.
- `catalog::object_entries(&ports)` é a busca de objeto por id ou hash (`ObjectEntry`: `asset`, `size`, `light`, `blocks_light`, `key()`); `set_object_tags` e `save_scatter_set` usam, e quem puser objeto no mapa deve usar.
- Importação: caminho **absoluto** (não há diálogo); imagem acima do limite passa por `fit_texture_image`; `import_kit` roda em `spawn_blocking` e devolve o resumo com os pulados. `import_texture` devolve o `hash` que o chão aceita.
- `save_scatter_set`: tamanho, luz e sombra saem do catálogo; a barra é presa nas faixas do `ScatterBrush`; nome já usado só com `replace: true`.

## Parada pelo instalador (`lifetime.rs`)

O MCP em execução prende o `.exe`, então o instalador pede a saída em `<app_dir>/mcp.stop` (`%USERPROFILE%\.daidalos\mcp.stop`; ver [`infra.md`](infra.md)).

- `stop_requested` confere o arquivo a cada 500 ms; presente, o `serve` termina a chamada em andamento e o processo sai com código 0. A IA precisa ser reaberta depois.
- Ao subir: arquivo com menos de 2 minutos (data de escrita contra o `WallClock`) → sai na hora; mais velho é sobra de instalação interrompida e é apagado.
- O nome e a pasta estão repetidos no `app-closed.nsh`; um teste confere que continuam iguais.

## Testes

`cargo test -p daidalos-app mcp`. `test_support.rs`: `TestMcp::new()` (banco em arquivo e stores numa `TempFolder`, `FixedWallClock`, `SequentialIdSource`, `InMemoryExportSink`), `TestMcp::over(biblioteca)` para o `ScriptedLibraryRepository`, `params(json!(…))` e `memory_stores()`. `serve/tests.rs` fala o protocolo por um duplex.

Ponta a ponta: `cargo test -p daidalos-app --test mcp_session`. Um cliente `rmcp` (feature `client`, só em dev-dependencies) lista as ferramentas, confere que todo esquema é portátil, monta um mapa, vê, exporta e tem um parâmetro desconhecido recusado, pela API pública (`serve`, `McpPorts`, os stores locais). **Ferramenta nova entra na lista do teste**, que confere o conjunto exato.

Teste à mão sem tocar na biblioteca real: rodar o `.exe --mcp` com `USERPROFILE` apontando para uma pasta temporária que já tenha `AppData\Roaming` e `Pictures` (os dados vão para `<pasta>\.daidalos`) (sem elas o sistema não informa as pastas). Antes, conferir para onde apontam, num processo com o mesmo ambiente (`[Environment]::GetFolderPath('ApplicationData')` e `'MyPictures'`): pasta redirecionada (OneDrive) não segue o `USERPROFILE`.
