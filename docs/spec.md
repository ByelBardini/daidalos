# Daidalos — Especificação inicial

> Editor de grids e mapas de batalha para RPG, com camadas, paredes, objetos e texturas, exportando imagens para usar em mesas virtuais (como o Lorkarium).

- **Status:** rascunho v0.3 (app local e distribuído; o servidor fica para a biblioteca compartilhada)
- **Data:** 2026-11-30, revista em 2026-12-10
- **Licença:** MIT, open source

---

## 1. Visão geral

O Daidalos é um **app desktop** para montar mapas em grid. O mestre pinta o chão, desenha paredes, posiciona objetos de uma biblioteca e organiza tudo em camadas. No fim, exporta uma imagem (PNG/JPG/WebP) pronta para os jogadores.

O app é **100% local**: sem conta e sem servidor, os mapas, as pastas, as tags, a lixeira e as imagens enviadas ficam no computador de quem usa. O mestre também pode pedir o mapa em conversa: o mesmo executável atende a IA instalada (Claude, ChatGPT e Codex, Gemini, Cursor, VS Code…) por **MCP**, na mesma máquina, e opera a mesma biblioteca. É distribuído como um instalador de Windows pelos releases do GitHub e se atualiza por dentro. Um **servidor** continua no repositório, só com contas e login, como base de uma futura biblioteca compartilhada.

### Objetivos
- Editor agradável e rápido de usar, com interface bonita
- Mapa sem limite de tamanho: cresce para qualquer lado (vertical, horizontal ou quadrado)
- Biblioteca de mapas já feitos para reabrir e editar
- Biblioteca de objetos e texturas (pacote inicial + uploads próprios)
- Fácil de passar para um amigo: instalar, abrir e usar, sem configurar nada
- Exportação em alta qualidade, com resolução por célula configurável
- Projeto de aprendizado: **tudo em Rust**

### Fora do escopo (por enquanto)
- Grid hexagonal
- Jogar no Daidalos (tokens, fichas, fog of war ao vivo): isso é papel do Lorkarium
- Sincronização dos mapas entre computadores
- Cadastro aberto ao público
- Instalador para Linux e macOS; certificado de assinatura de código
- Edição colaborativa em tempo real
- Escala do mundo (metros/pés por célula) e régua de medição: célula é só célula

---

## 2. Decisões tomadas

| Tema | Decisão |
|---|---|
| Linguagem | Rust em tudo (cliente e servidor) |
| Cliente | App desktop com **Dioxus** (desktop/webview), estilo em CSS |
| Dados do app | **SQLite** local (`%USERPROFILE%\.daidalos`), acesso via **SQLx**; texturas e objetos importados em pastas ao lado |
| Login no app | Não há: o app não fala com servidor |
| Servidor | Rust com **Axum** + **PostgreSQL**, só contas e login; base da futura biblioteca compartilhada |
| Login no servidor | Usuário e senha (Argon2id) + token de sessão |
| Distribuição | Instalador **NSIS** próprio, por usuário, sem admin; release automática no GitHub |
| Atualização | O app checa ao abrir e oferece "Atualizar agora" ou "Depois"; instalador assinado (minisign) |
| Versão | `0.x`; a `1.0.0` só quando o dono do projeto pedir |
| Grid | Somente quadrado |
| Tamanho do mapa | Canvas infinito |
| Paredes | Livres (polilinhas/polígonos), com snap opcional no grid |
| Portas e janelas | Elementos da parede: abrem um vão e têm sprite próprio |
| Camadas | Livres do usuário + anotações do mestre + iluminação |
| Chão | Pintura por célula **e** pincel livre/preenchimento |
| Assets | Pacote inicial (CC0) + upload. Futuro: geração de assets com IA |
| Salvamento | Autosave + undo/redo |
| Exportação | PNG/JPG/WebP, pixels por célula, escolha de camadas e grid |
| Lorkarium | Só exportar arquivo (sem integração direta) |
| Assistente (MCP) | O próprio executável com `--mcp` (sem janela, stdio, crate `rmcp`), para a IA instalada na mesma máquina que abra um servidor MCP local; faz o que o editor e a biblioteca fazem, menos apagar de vez |
| Idioma | Português, com i18n preparado |
| Tema | Só escuro |
| Arquivo local | Pacote portátil `.daidalos` (zip com mapa + assets), com importar/exportar |

---

## 3. Arquitetura

```
┌─────────────────────────────┐   latest.json + instalador   ┌──────────────────┐
│  daidalos-app (Dioxus)      │ ◄─────────────────────────── │  GitHub Releases │
│  editor, biblioteca, export │                              └──────────────────┘
└───────┬──────────────┬──────┘
        │ usa          │ lê e grava
┌───────▼───────┐  %USERPROFILE%\.daidalos: library.db (SQLite), textures/, objects/
│ daidalos-core │
└───────▲───────┘  ┌──────────────────────────┐
        │ usa      │  daidalos-server (Axum)  │ ───► PostgreSQL (contas e sessões)
        └───────── │  contas e login          │
                   └──────────────────────────┘
```

O app e o servidor não se falam hoje.

### Servidor MCP (`daidalos-app --mcp`)
Processo à parte do app aberto, sem janela, iniciado pela IA: fala o protocolo pelo stdio (o log vai ao stderr) e usa o mesmo `library.db`, os mesmos stores e o mesmo renderizador (`app/src/mcp/`, sem crate nova). Os dois processos se entendem pelo banco: o app aberto percebe a escrita de fora (`PRAGMA data_version`) e redesenha; a gravação segue o `doc_version`, e o MCP relê e reaplica em vez de sobrescrever. O instalador pede a saída do processo por `%USERPROFILE%\.daidalos\mcp.stop`, para não prender o `.exe`.

### Workspace Cargo

| Crate | Responsabilidade |
|---|---|
| `daidalos-core` | Modelo de dados do mapa, geometria, serialização (serde), comandos de undo/redo, **renderizador de exportação** (tiny-skia). Sem UI e sem rede. |
| `daidalos-api` | Tipos com validação: os da biblioteca (contrato interno do app e base da compartilhada) e os do login |
| `daidalos-app` | App Dioxus: editor, biblioteca, banco local e atualização |
| `daidalos-server` | Axum + SQLx, migrações, CLI de administração |

### Renderização: dois caminhos, um modelo
- **Editor (tela):** o viewport é desenhado como **SVG gerado pelo Dioxus** (padrões de textura, polígonos, `transform`, máscaras), sem JavaScript. Só o que está visível no viewport é renderizado.
- **Exportação (arquivo):** `daidalos-core` rasteriza o mesmo documento com **tiny-skia** e codifica com o crate `image`.
- **Risco:** os dois renderizadores divergirem. **Mitigação:** regras de desenho simples e bem definidas no core, e testes de "imagem de referência" (golden tests) na exportação.
- **Borda suave do pincel:** o tiny-skia não tem blur. Para cada traço, o core desenha a máscara (alfa) num `Pixmap`, aplica um **box blur em 3 passadas** (aproxima o gaussiano, implementado no próprio core) e usa a máscara para recortar a textura. No editor, o mesmo efeito vem de `feGaussianBlur` numa máscara SVG.
- **Spike obrigatório na fase 1:** validar o desempenho do SVG no Dioxus com mapas grandes (meta na seção 9). Se não aguentar, alternativas: canvas via `web-sys`/`eval`, ou renderizar tiles com tiny-skia e mostrar como imagens.

### Camada de persistência no cliente
As telas acessam a biblioteca por um trait (`LibraryRepository`: mapas, pastas, tags, lixeira), hoje implementado sobre o SQLite local. Texturas e objetos importados têm portas próprias, em pastas. Uma biblioteca compartilhada futura entra por essas portas, sem mudar o editor.

---

## 4. Modelo de dados do mapa

### Sistema de coordenadas
- Unidade do mundo = **1 célula** (`f32`). A célula `(0,0)` vai de `(0.0, 0.0)` a `(1.0, 1.0)`.
- Canvas infinito: coordenadas podem ser negativas. Os **limites do mapa** são calculados a partir do conteúdo, ou definidos manualmente por uma **área de exportação**.
- Pixels só existem na exportação: `px = unidade × pixels_por_célula`.

### Documento (versão do esquema `1`)

```rust
struct MapDocument {
    schema_version: u32,
    name: String,
    grid: GridSettings,          // cor, espessura, opacidade, estilo (linha/pontilhado)
    background: Color,
    lighting: LightingSettings,  // ligada ou não + ambiente (cor, escuridão) do mapa
    export_area: Option<Rect>,   // None = enquadrar todo o conteúdo
    layers: Vec<Layer>,          // ordem = ordem de desenho (de baixo para cima)
}

struct Layer {
    id: Uuid,
    name: String,
    kind: LayerKind,             // Floor | Walls | Objects | Lighting | Notes
    visible: bool,
    locked: bool,
    opacity: f32,
    exportable: bool,            // Notes é sempre false (fora da imagem dos jogadores)
    content: LayerContent,       // conteúdo de acordo com o kind
}
```

O usuário cria quantas camadas quiser, de qualquer tipo, e pode renomear, reordenar, ocultar, travar e ajustar a opacidade. Cada tipo de camada aceita as ferramentas correspondentes.

### Conteúdo por tipo de camada

**Chão (`Floor`)**
- Uma lista só de itens (`AreaFill`), na **ordem de pintura**: o último fica por cima, seja forma, traço ou célula
- O que o item cobre: uma forma (retângulo, elipse ou polígono), um traço de pincel (pontos, largura de 0,25 a 10 células, suavidade da borda de 0 a 1) ou um conjunto de células (cada arraste de "pintar célula" é um item; não há blocos fixos)
- Pintura: cor ou textura; só a forma tem contorno
- Recortes da borracha "por onde passa": traços guardados no próprio item, que apagam só o miolo e acompanham a forma movida ou redimensionada
- Textura com escala (0,25 a 8 células por ladrilho), rotação (na aba Textura, em passos de 15°) e deslocamento do padrão em X e Y (de 0 até a escala na aba; o documento aceita −8 a 8)

**Paredes (`Walls`)**
- `Wall`: lista de pontos, aberta ou fechada, espessura, `Paint` (cor ou textura), estilo das juntas, e as suas aberturas (`Wall { openings }`)
- `Opening`: porta ou janela que **vive dentro da parede** (nunca solta; apagar a parede leva as aberturas)
  - segmento da parede e posição do centro ao longo dele (0.0–1.0), largura de 0,5 a 4 células
  - tipo (`Door` | `Window`), sprite embutido do tipo, porta aberta ou fechada e espelhamento (X: lado da dobradiça; Y: lado de abrir)
  - **abre um vão** na parede: o trecho coberto não é desenhado
  - se a parede é movida ou editada, a abertura acompanha
  - na iluminação (fase 3): porta bloqueia luz, janela deixa passar

**Objetos (`Objects`)**
- `Placed`: asset, posição, rotação, escala, espelhamento H/V, tingimento (cor + intensidade), `group_id` opcional
- O pincel de dispersão gera objetos `Placed` comuns, com variação aleatória de asset, rotação e escala

**Iluminação (`Lighting`)** (fase 3)
- O ambiente (cor + escuridão) e o liga/desliga são **do mapa**, não da camada; mapa novo e antigo nascem desligados
- `PointLight`: posição, raio, cor, intensidade, suavidade da queda
- `LightArea`: retângulo, elipse ou polígono que troca o ambiente ali, é escuridão mágica (nada ilumina) ou é uma fonte de luz (cor, intensidade, raio a partir do contorno e suavidade; paredes fazem sombra)
- Objeto pode emitir luz (do centro; o raio não escala) e bloquear luz (pela caixa girada)
- Sombras projetadas pelas paredes e pelos objetos que bloqueiam (polígono de visibilidade); porta bloqueia, janela deixa passar

**Anotações (`Notes`)**
- `Note`: posição, texto (puro, até 2.000 caracteres), ícone e cor. Só o mestre vê: aparece no editor e, se ele pedir, na **imagem do mestre** (§7). A imagem dos jogadores **nunca** leva nota

---

## 5. Funcionalidades do editor

### Navegação
- Pan (botão do meio, espaço + arrastar), zoom com roda do mouse centrado no cursor
- "Enquadrar tudo" e "ir para a origem"
- Minimapa no canto inferior direito: o mapa sem grid nem notas e o retângulo da vista; clicar ou arrastar leva a vista ao ponto; `M` e o botão do rodapé o escondem até fechar o app

### Ferramentas
| Ferramenta | Comportamento |
|---|---|
| Selecionar | Clique, seleção em caixa, Shift para adicionar; mover/girar/escalar com alças |
| Pintar célula | Pinta a textura escolhida célula a célula; arrastar pinta várias |
| Pincel de textura | Traço livre com largura e suavidade |
| Preenchimento | Desenha um polígono (ou retângulo) e preenche com textura |
| Borracha | Apaga célula, traço ou área conforme a camada ativa |
| Parede | Clica ponto a ponto; duplo clique encerra; fechar no primeiro ponto cria polígono |
| Porta/Janela | Passa o mouse sobre uma parede, mostra a prévia encaixada; clique coloca 1 célula e arraste escolhe a largura |
| Objeto | Escolhe na biblioteca e clica para posicionar |
| Dispersão | Pincel que espalha objetos de um conjunto escolhido |
| Luz | Posiciona luzes (fase 3) |
| Nota (N) | Cria anotação do mestre presa a um ponto do mapa |

### Snap
- Snap no grid liga/desliga (tecla segurada inverte temporariamente)
- Pontos de snap: cantos, centros e meios das bordas das células
- Ângulos de rotação em passos de 15° (opcional)

### Edição
- Copiar, colar, duplicar, agrupar/desagrupar, apagar
- Espelhar horizontal/vertical, trazer para frente/enviar para trás
- **Undo/redo** com padrão de comando (histórico de pelo menos 200 passos por sessão)

### Atalhos (iniciais)
`V` selecionar · `B` pincel · `G` preenchimento · `W` parede · `D` porta/janela · `O` objeto · `E` borracha · `Ctrl+Z` / `Ctrl+Y` · `Ctrl+C` / `Ctrl+V` / `Ctrl+D` · `Ctrl+G` agrupar · `Del` apagar · `#` mostrar/ocultar grid · `M` mostrar/ocultar minimapa

### Salvamento
- **Autosave** no banco local com debounce (~2 s depois da última alteração), ao sair do mapa e ao fechar o app; se não der para gravar, o app pergunta antes de sair
- Indicador de estado: "salvo", "salvando…", "erro ao salvar" (tenta de novo sozinho)
- Controle de versão otimista (`doc_version`): se o mapa mudou em outro lugar (outra janela), avisa em vez de sobrescrever

### Por uma IA (MCP)
- Ligação pelo item **Conectar uma IA** da biblioteca: a pessoa escolhe a IA (Claude Code, Claude Desktop, ChatGPT e Codex, Gemini CLI, Cursor, VS Code ou Outra) e o app mostra onde colar e copia o trecho dela; o app não escreve no arquivo de outro programa
- Os esquemas das ferramentas saem no subconjunto de JSON Schema que todo cliente aceita, e nenhum texto publicado cita uma IA específica
- Faz pelas ferramentas o que o editor e a biblioteca fazem: mapas, pastas e tags; camadas, notas e grid; chão e borracha; paredes, portas e janelas; objetos e dispersão; luzes e áreas de luz; importar textura, objeto e kit por caminho no computador; ver e exportar
- **Ver o mapa** devolve a imagem do renderizador da exportação, com réguas em células (não é foto da janela e funciona com o app fechado)
- Apagar mapa ou pasta é só mandar para a lixeira; não há apagar de vez, esvaziar, apagar tag nem remover kit
- Exportação em `Imagens\Daidalos`, sem sobrescrever
- O desfazer da IA vale para a conversa dela; o `Ctrl+Z` do app não alcança essas mudanças
- Nomes, descrições e erros das ferramentas em inglês (são lidos pelo modelo)

---

## 6. Bibliotecas

### Biblioteca de mapas
- Lista em grade com **miniaturas** do mapa como sairia na exportação (área marcada ou todo o conteúdo, camadas visíveis e exportáveis, iluminação e grid, sem as notas do mestre), inteiras no cartão; enquanto não há uma, o fundo e o grid
- **Pastas** (aninhadas) e **tags**, com busca por nome e tag
- Ações: abrir, renomear, mover, **duplicar como modelo**, apagar (vai para a lixeira)
- **Lixeira** de 30 dias, expurgada quando o app abre

### Biblioteca de assets
- Tipos: **textura de chão**, **textura de parede**, **objeto**
- Origem: **pacote inicial embutido** (somente leitura) + **uploads do usuário**
  - Pacote inicial: **somente assets CC0**, com origem e licença verificadas e registradas em `app/assets/CREDITS.md`
  - Mínimo do pacote: ~10 texturas de chão, ~5 de parede, ~30 objetos e sprites de porta e janela. A escolha dos conjuntos acontece na fase 1
- Organização por categorias/pastas e tags, com busca
- Upload: PNG/WebP/JPG, validação de tamanho e formato, miniatura automática
- Conjuntos de dispersão: grupos de objetos usados pelo pincel de dispersão
- Cache local no app, indexado pelo hash do conteúdo
- **Futuro:** gerar texturas e objetos com IA (artifacts)

---

## 7. Exportação

- Formatos: **PNG**, **JPG** (qualidade ajustável) e **WebP** (com perdas, qualidade ajustável, ou sem perdas)
  - PNG e JPG pelo crate `image`; WebP pelo crate `webp` (libwebp), porque o `image` só gera WebP sem perdas
- **Pixels por célula** configurável (ex.: 50, 70, 100, 140, 200)
- Escolha de quais **camadas** entram e se o **grid** aparece
- Área: todo o conteúdo ou a área de exportação definida no mapa
- **Imagem do mestre** (opção do diálogo, sempre desmarcada ao abrir e só com nota em camada visível): o mapa com os pinos numerados e, à direita, a legenda com o texto de cada nota, no mesmo arquivo; o nome sugerido é "<mapa> (mestre)"
- Mostra as dimensões finais em pixels e avisa quando a imagem fica muito grande (ex.: acima de 16.384 px de lado ou ~1 GB de memória)
- Feita **no app**, com o renderizador do `daidalos-core`, em segundo plano com barra de progresso
- Para usar no Lorkarium: salvar o arquivo e enviar manualmente
- **Formato Lorkarium** (`.lkmap`, no mesmo diálogo): um JSON com o fundo em WebP (com a iluminação do mapa desenhada, sem grid nem notas), o grid, as paredes, as portas (abertas ou fechadas), as janelas (como grade) e as luzes pontuais e de objetos; visão "escuro" com a escuridão ligada, senão "luz do dia". Cada camada de objetos pode virar tokens (um por objeto, encaixado na grade em passos de meia casa, com giro e espelho na imagem; até 500 tokens e 100 imagens diferentes) ou ficar só desenhada. Objetos que barram luz (como barreira) e notas não vão; áreas de luz e escuridão mágica só aparecem no desenho do fundo, sem efeito no Lorkarium. Recusa acima de 100 × 100 casas, 500 paredes, 4000 segmentos ou 100 luzes; o fundo é reduzido para o lado caber em 4096 px. O usuário leva o arquivo na mão e importa no Lorkarium

---

## 8. Dados, distribuição e servidor

### Dados no computador
Tudo o que o usuário cria fica em `%USERPROFILE%\.daidalos`:

| Item | Conteúdo |
|---|---|
| `library.db` | SQLite: pastas, mapas (documento em JSON, `schema_version`, `doc_version`), tags e lixeira |
| `library.db.bak` | Cópia feita antes da última migração do banco |
| `textures/` | Texturas enviadas, nomeadas pelo hash do conteúdo |
| `objects/` | Objetos importados (pelo hash) e o índice deles |

- Backup é copiar a pasta inteira com o app fechado
- O banco é migrado ao abrir. Um banco criado por um app mais novo é recusado sem ser alterado
- Migrações de esquema do documento ficam no `daidalos-core`: mapa antigo continua abrindo

### Instalação
- Instalador NSIS com a cara do app, só Windows, por usuário, sem pedir admin e sem escolher pasta
- Baixa o WebView2 só se faltar
- Sem certificado de código: o SmartScreen avisa na primeira instalação
- Desinstalar **mantém os dados**; a caixa "Apagar também meus mapas, texturas e objetos" vem desmarcada

### Releases
- Cada push na `main` roda o workflow de release. Só publica quando há commit `feat`, `fix`, `perf` ou breaking desde a última tag
- Em 0.x, `feat` ou breaking sobe o minor; `fix` e `perf`, o patch. A primeira versão é a `0.1.0`
- A release só fica pública com os três arquivos: o instalador, a assinatura e o `latest.json`

### Atualização
- O app checa o `latest.json` da release mais nova ao abrir. Sem internet, silêncio
- Aviso na biblioteca com "Atualizar agora" e "Depois"; ninguém é interrompido no meio de um mapa
- A assinatura do instalador é conferida antes de ele rodar; o app fecha, instala e abre de novo

### Servidor (base da biblioteca compartilhada)
O app não depende dele. Hoje tem só contas:
- Usuário e senha com hash **Argon2id**
- Login devolve um **token de sessão opaco**. O servidor guarda só o hash do token, com expiração
- Papéis: `admin` e `user`. Contas criadas pelo admin via CLI (`daidalos-server user create`). Cadastro aberto fica para o futuro
- Rate limit no login: 5 tentativas por minuto por IP + usuário; o 429 vai **sem** `Retry-After` e sem tempo no corpo (a interface nunca diz quando a espera acaba)
- Banco: `users` e `sessions`, com `sqlx migrate`
- API: `POST /auth/login`, `POST /auth/logout`, `GET /me`, `GET /health`
- Implantação: `infra/compose/compose.yaml` (servidor e Postgres), configuração por variáveis de ambiente, HTTPS via proxy reverso

---

## 9. Requisitos não funcionais

- **Desempenho do editor:** pan e zoom fluidos (~60 fps) com um mapa de 200×200 células, 3.000 objetos e 300 paredes
- **Plataformas:** Windows primeiro; Linux e macOS sem esforço extra, já que o Dioxus suporta os três
- **i18n:** textos via **Fluent** (`fluent`), PT-BR padrão e inglês depois
- **Qualidade:** `cargo fmt`, `clippy` sem avisos e testes no CI (GitHub Actions)
- **Testes:** unidade no core (geometria, comandos, serialização), golden tests da exportação, banco local do app em SQLite e integração do servidor com Postgres em container
- **Interface:** tema **escuro único**, com cores em variáveis CSS (deixa um tema claro possível no futuro sem refazer nada)
- **Acessibilidade básica:** navegação por teclado nos painéis e contraste adequado

---

## 10. Fases

### Fase 0: Fundação
- Workspace Cargo com os quatro crates, CI, README
- Spike do viewport SVG no Dioxus (desempenho)

### Fase 1: Editor e biblioteca local
- Canvas infinito, pan e zoom, grid configurável
- Camadas livres (criar, ordenar, ocultar, travar, opacidade)
- Chão: pintar célula, pincel e preenchimento
- Paredes livres com textura e snap
- Objetos: posicionar, mover, girar, escalar, espelhar, tingir, agrupar, duplicar
- Portas e janelas presas às paredes
- Anotações do mestre
- Undo/redo e autosave
- Biblioteca de mapas local (SQLite) com pastas, tags, lixeira e duplicar como modelo
- Pacote inicial de assets + upload local

### Fase 2: Distribuição
- Instalador próprio, release automática no GitHub e atualização por dentro do app

### Fase 3: Ambientação
- Pincel de dispersão
- Camada de iluminação com sombras projetadas pelas paredes (portas bloqueiam luz, janelas deixam passar)

### Próximos planos
- Exportação PNG/JPG/WebP com pixels por célula e escolha de camadas/grid
- Pacote `.daidalos`: backup e troca de mapas entre amigos

### Futuro
- Biblioteca compartilhada no servidor (mapas e assets, com o login que já existe)
- Geração de assets com IA
- Histórico de versões do mapa
- Grid hexagonal
- Cadastro aberto
- Integração direta com o Lorkarium
- Linux e macOS com instalador; certificado de assinatura de código

---

## 11. Formato do pacote `.daidalos`

Arquivo zip com:

```
mapa.daidalos
├── manifest.json     # versão do formato, schema_version, nome, data, app que gerou
├── map.json          # MapDocument
├── thumbnail.webp
└── assets/
    ├── {hash}.png    # só os assets de usuário usados no mapa
    └── assets.json   # metadados (nome, tipo, categoria, tags)
```

- Assets do pacote inicial não vão no arquivo: são referenciados por ID e já existem em qualquer instalação
- Na importação, assets com o mesmo hash não são duplicados
- Usos: backup de um mapa e compartilhar mapas
- Ainda não implementado; o backup da biblioteca inteira é a cópia da pasta de dados (§8)

---

## 12. Em aberto

Nada por enquanto. Novas dúvidas entram aqui.
