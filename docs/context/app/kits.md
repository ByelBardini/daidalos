# app — kits de assets

Um kit é uma pasta de imagens que vira objetos e texturas de uma vez. Código em `app/src/services/objects/kits/`, reexportado por `services`.

## `kit.json`

Opcional, na raiz da pasta. `KitManifest::parse(texto)` (`kits/manifest.rs`) aceita o BOM UTF-8 e valida o arquivo inteiro: um campo recusado invalida tudo, com `ManifestProblem` citando o campo e o valor (`Json` traz a linha e cobre também campo desconhecido e tipo errado). Todos os campos são opcionais.

| Campo | Faixa | Sem ele |
| ----- | ----- | ------- |
| `nome` | 1 a 80 caracteres, sem caractere de controle, aparado | nome da pasta |
| `px_por_celula` | inteiro, 10 a 1000 (`KitPixelsPerCell`) | 200 |
| `objetos.<caminho>.nome`, `texturas.<caminho>.nome` | igual a `nome` | nome do arquivo sem extensão |
| `objetos.<caminho>.celulas` | `[largura, altura]`, faixa do `ObjectSize` (0,1 a 40) | sai dos pixels originais |
| `objetos.<caminho>.luz` | `{ cor: "#rrggbb", raio: 0,5 a 40 }`; o que faltar vem do `LightSource::DEFAULT`, de onde saem sempre intensidade 0,9 e suavidade 0,5 | sem luz |
| `objetos.<caminho>.bloqueia_luz` | booleano | `false` |
| `objetos.<caminho>.tags` | até 20 textos válidos como `TagName` (1 a 40 caracteres, aparados); repetidos (sem caixa) viram a primeira grafia antes de contar. `texturas` não aceita | sem tags |

`<caminho>` é relativo à pasta do kit, com `/`, comparado exatamente (com caixa). Entrada de arquivo inexistente é ignorada; entrada de `objetos` não vale para uma textura, nem o contrário.

## Plano da pasta

`KitPlan::from_folder(nome_da_pasta, caminhos, texto_do_kit_json)` (`kits/plan.rs`) é puro: quem lista a pasta e lê os arquivos é o chamador.

- Entram só `.png`, `.jpg`, `.jpeg` e `.webp` (extensão sem caixa). Arquivo ou pasta começando com `.` fica fora.
- Primeira pasta `texturas` (sem caixa) → `KitAssetKind::Texture`; o resto é `Object`, inclusive `moveis/texturas/a.png`.
- `group`: as subpastas unidas por ` / `, sem o `texturas` inicial; `None` na raiz.
- Ordem de `entries`: raiz, depois grupos em ordem alfabética, por nome (o já resolvido) dentro do grupo, caminho no desempate; tudo sem caixa. Objetos e texturas vêm misturados.
- Nome vindo da pasta ou do arquivo é aparado e cortado em 80 caracteres; pasta sem nome vira `Kit`.
- `kit.json` inválido vale como ausente e o motivo fica em `KitPlan::problem`.
- `plan.object_size(&entry, OriginalPixels { width, height })`: `celulas` vence; senão pixels ÷ `px_por_celula`, encolhido ou crescido sem deformar até caber em 0,1..=40. `None` quando a proporção passa de 400:1, um lado é 0 ou passa de 65535 px.

## Índice dos kits

`KitStore` (`kits/store.rs`, `Send + Sync`: a importação roda numa thread) lista, grava e remove os kits. Adaptadores: `LocalKitStore` (`at(pasta)` ou `in_data_dir()`, em `<dados>/.daidalos/objects/kits/index.json`) e o fake `InMemoryKitStore`.

- `Kit { name, objects, textures }`; `KitObject { hash, name, group, size, light, blocks_light, tags }` (`tags` com `#[serde(default)]`: índice gravado antes abre sem elas; reimportar troca as do kit); `KitTexture { hash, name, group, average }`.
- `list()` vem em ordem alfabética sem caixa; sem o arquivo, vazio.
- `save(kit)` apara o nome e substitui por inteiro o kit de mesmo nome (sem caixa e sem espaços nas pontas). `remove(nome)` casa igual; nome inexistente é `Ok`.
- O índice só lista: as imagens ficam por hash em `objects/` e `textures/`, e `remove` não as apaga.
- Escrito em `index.json.tmp` e renomeado, com `save` e `remove` sob o `FileLock` do índice (ver abaixo). Índice ilegível é `KitStoreError::CorruptIndex` e não é sobrescrito.
- **Trava entre processos** (`services/file_lock.rs`, `FileLock`): a janela e o `--mcp` gravam os mesmos arquivos, então todo ler-mudar-gravar dos quatro índices (`objects/index.json`, `kits/index.json`, `tags.json`, `scatter-sets.json`) segura um `<índice>.lock` (`File::lock`), que também exclui threads. O `.lock` fica na pasta. Índice novo que seja relido para gravar entra na mesma regra; a leitura pura não trava (a gravação é por rename).
- A imagem de um objeto de kit entra por `ObjectStore::keep(bytes)`: valida pelo core e grava sob o hash **sem** entrar em "Seus objetos" (`list()`). A de textura entra por `TextureStore::import`, que já não tem índice.

## Importação

`import_kit(&ports, &cancel, progresso)` (`kits/importer.rs`) é síncrona: quem chama a roda numa thread. `KitImportPorts { folder, objects, textures, kits }` recebe as portas por referência. A pasta é lida por `KitFolder` (`kits/folder.rs`: `LocalKitFolder::at(pasta)`, fake `InMemoryKitFolder`), que lista recursivamente, com `/` e a caixa do disco, sem seguir link simbólico nem junção. A pasta escolhe-se por `KitFolderPicker` (`services/textures/folder_picker.rs`, onde o `rfd` é permitido; fake `ScriptedFolderPicker`).

Ordem:

1. `KitStore::list()`: índice ilegível falha antes de ler qualquer imagem.
2. Lista a pasta, lê o `kit.json` (UTF-8 com perda, para um arquivo em outra codificação virar `problem`) e monta o `KitPlan`.
3. Mais de `MAX_KIT_IMAGES` (2000) → `TooManyImages`, sem ler imagem.
4. Uma imagem por vez: lê, `fit_texture_image` do core, tamanho pelos pixels originais, e guarda (`ObjectStore::keep` ou `TextureStore::import`). `KitProgress { name, done, total }` sai com `done = 0` e depois de cada imagem, inclusive as puladas.
5. Nenhuma entrou → `NoImages`. Senão `KitStore::save`, que substitui o kit de mesmo nome.

- `cancel` (`AtomicBool`) é conferido antes de cada imagem e antes do `save` → `Cancelled`.
- Todo `KitImportError` deixa o índice como estava. Imagens já gravadas por hash ficam no disco, sem aparecer em lista.
- Falha do cache ao gravar uma imagem (disco cheio, permissão) para a importação: `ImageStore { path, reason }`. Falha ao listar a pasta ou uma subpasta: `Folder`.
- Resumo: `KitSummary { name, objects, textures, reduced, skipped, manifest_problem }`. `reduced` conta só as que entraram.
- `skipped` traz o caminho relativo e um `SkipReason`: `Unreadable`, `SourceTooLarge` (lado acima de 16384 px), `Image` (formato ou arquivo corrompido) ou `Unplaceable` (objeto sem tamanho em `object_size`; não é guardado). `kit.json` que está na pasta e não pôde ser lido entra aí como `Unreadable`.

## Host, estado e driver

`KitHost` (em `main.rs`, acima das rotas, nas duas cenas) só chama `use_kit_contexts(portas)` (`state/kit_driver.rs`), que põe no contexto:

- `Signal<KitImportStatus>`: `Idle`, `Running { name, done, total }` (`total = 0` enquanto a pasta é listada, com o nome da pasta), `Done(KitSummary)`, `Failed(KitFailure)`; `KitFailure` é `Import(KitImportError)` ou `Interrupted` (pânico, thread que não abriu).
- `Signal<KitCatalog>`: `Ready(Vec<Kit>)` ou `Unreadable`; `kits()` devolve a lista (vazia se ilegível). Lido ao montar o host.
- `Signal<KitRevision>`: muda a cada releitura do índice depois da primeira. É o gatilho de quem guarda algo derivado das imagens dos kits.
- `KitDriver`: `start()` (pergunta a pasta; nada com trabalho rodando ou diálogo fechado), `cancel()` (volta a `Idle` na hora), `dismiss()` (nada em `Running`), `remove(nome) -> Result<(), KitStoreError>` e `retry()` (os dois releem o índice, também quando falham).

O catálogo é relido antes de publicar `Done`, quando a importação falha em `Index` e quando um trabalho cancelado tarde demais chegou a gravar o kit. O trabalho (`state/kit_import.rs`) roda pelo `ExportExecutor`, um por vez.

`KitPorts { picker, folders, kits, objects, textures, executor }`: `objects` e `textures` são `Send + Sync` e são as mesmas instâncias que o `main.rs` põe no contexto como `Arc<dyn ObjectStore>` e `Arc<dyn TextureStore>`; `kits` é o único `Arc<dyn KitStore>` do app. `folders` é a porta `KitFolderOpener` (`LocalKitFolderOpener`; fake `EmptyKitFolderOpener`). Teste de tela: `use_kit_contexts(|| KitPorts::in_memory(Arc::new(InMemoryKitStore::default())))` no componente raiz.

## Componentes

Em `app/src/components/`, sem nada a desenhar fora do host (`try_use_context`); textos em `i18n/pt-BR/kits.ftl`.

- `KitJob {}` (`kit_job.rs`): andamento com "Cancelar", resumo ou erro com "Dispensar". `KitJobView { status, on_action }` é a versão por props. O resumo cita até 5 arquivos de fora e conta o resto; o `kit.json` ilegível vira a linha do manifesto, não um arquivo de fora. Os motivos saem do Fluent por variante, nunca o `Display` em inglês.
- `KitRemoveDialog { name, on_cancel, on_removed }` (`kit_remove_dialog.rs`): confirma, remove pelo driver e chama `on_removed`; se o índice recusa, fica aberto com o erro.
- `kit_counts(&translator, objetos, texturas)`: "9 objetos · 4 texturas", sem a metade que for zero.

## Tela Kits (`app/src/routes/kits/`, rota `/kits`)

`KitsRoute` (`Route::Kits {}`) monta a `KitsScreen { side, on_library }` com o `KitsSidePanel` da biblioteca; "Biblioteca" no caminho abre a raiz e volta a `/`. A tela lê catálogo, andamento e revisão do contexto do `KitHost` e é a `library-frame` com `main.kit-page`.

- Cabeçalho: "Kits", "3 kits" (só com kits) e "Importar kit…" (`KitDriver::start`), desabilitado com trabalho rodando; logo abaixo, o `KitJob`.
- `Ready` com kits: `ul.kit-list`, uma linha por kit (`kit_rows.rs`) com até 4 miniaturas (objetos, depois texturas; arquivo fora do cache = só o papel; `key` por posição, o hash se repete), `kit_counts` e "Remover" (`aria-label` com o nome), que só abre o `KitRemoveDialog`.
- `Ready` vazio: "Nenhum kit ainda" e o que é um kit. `Unreadable`: o aviso e "Tentar de novo" (`KitDriver::retry`).
- Testes em `routes/kits/tests.rs`: tela por `use_kit_contexts` com stores em memória, rota pelo `RoutedApp`.
