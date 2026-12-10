# Daidalos — Especificação inicial

> Editor de grids e mapas de batalha para RPG, com camadas, paredes, objetos e texturas, exportando imagens para usar em mesas virtuais (como o Lorkarium).

- **Status:** rascunho v0.2 (ideia inicial mapeada, sem pontos em aberto)
- **Data:** 2026-11-30
- **Licença:** MIT, open source

---

## 1. Visão geral

O Daidalos é um **app desktop** para montar mapas em grid. O mestre pinta o chão, desenha paredes, posiciona objetos de uma biblioteca e organiza tudo em camadas. No fim, exporta uma imagem (PNG/JPG/WebP) pronta para os jogadores.

Os mapas e os assets ficam num **servidor próprio** (hospedado numa VPS), com login. Assim a biblioteca de mapas e de objetos é a mesma em qualquer máquina.

### Objetivos
- Editor agradável e rápido de usar, com interface bonita
- Mapa sem limite de tamanho: cresce para qualquer lado (vertical, horizontal ou quadrado)
- Biblioteca de mapas já feitos para reabrir e editar
- Biblioteca de objetos e texturas (pacote inicial + uploads próprios)
- Exportação em alta qualidade, com resolução por célula configurável
- Projeto de aprendizado: **tudo em Rust**

### Fora do escopo (por enquanto)
- Grid hexagonal
- Jogar no Daidalos (tokens, fichas, fog of war ao vivo): isso é papel do Lorkarium
- Modo offline com sincronização
- Cadastro aberto ao público
- Edição colaborativa em tempo real
- Escala do mundo (metros/pés por célula) e régua de medição: célula é só célula

---

## 2. Decisões tomadas

| Tema | Decisão |
|---|---|
| Linguagem | Rust em tudo (cliente e servidor) |
| Cliente | App desktop com **Dioxus** (desktop/webview), estilo em CSS |
| Servidor | Rust com **Axum** |
| Banco | **PostgreSQL**, acesso via **SQLx** |
| Arquivos | Storage compatível com **S3** (MinIO local, qualquer S3 em produção) |
| Hospedagem | **Docker** em VPS (docker-compose: servidor + Postgres + MinIO) |
| Usuários | Só o dono por enquanto, mas modelo multiusuário pronto |
| Login | Usuário e senha (Argon2id) + token de sessão |
| Conectividade | App exige servidor; sem modo offline |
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
| Idioma | Português, com i18n preparado |
| Tema | Só escuro |
| Arquivo local | Pacote portátil `.daidalos` (zip com mapa + assets), com importar/exportar |
| MVP | Editor primeiro; servidor e login na fase 2 |

---

## 3. Arquitetura

```
┌─────────────────────────────┐        HTTPS/JSON         ┌──────────────────────────┐
│  daidalos-app (Dioxus)      │ ────────────────────────► │  daidalos-server (Axum)  │
│  editor, biblioteca, export │ ◄──────────────────────── │  auth, mapas, assets     │
│  cache local de assets      │                           └─────┬──────────────┬─────┘
└──────────────┬──────────────┘                                 │              │
               │ usa                                      PostgreSQL      S3 / MinIO
        ┌──────▼───────┐                                 (metadados,     (imagens dos
        │ daidalos-core│◄───── usado também pelo servidor  documentos)     assets, thumbs)
        └──────────────┘
```

### Workspace Cargo

| Crate | Responsabilidade |
|---|---|
| `daidalos-core` | Modelo de dados do mapa, geometria, serialização (serde), comandos de undo/redo, **renderizador de exportação** (tiny-skia). Sem UI e sem rede. |
| `daidalos-api` | Tipos compartilhados da API (requests/responses), versão do esquema |
| `daidalos-app` | App Dioxus: editor, biblioteca, telas de login e configurações |
| `daidalos-server` | Axum + SQLx + cliente S3, migrações, CLI de administração |

### Renderização: dois caminhos, um modelo
- **Editor (tela):** o viewport é desenhado como **SVG gerado pelo Dioxus** (padrões de textura, polígonos, `transform`, máscaras), sem JavaScript. Só o que está visível no viewport é renderizado.
- **Exportação (arquivo):** `daidalos-core` rasteriza o mesmo documento com **tiny-skia** e codifica com o crate `image`.
- **Risco:** os dois renderizadores divergirem. **Mitigação:** regras de desenho simples e bem definidas no core, e testes de "imagem de referência" (golden tests) na exportação.
- **Borda suave do pincel:** o tiny-skia não tem blur. Para cada traço, o core desenha a máscara (alfa) num `Pixmap`, aplica um **box blur em 3 passadas** (aproxima o gaussiano, implementado no próprio core) e usa a máscara para recortar a textura. No editor, o mesmo efeito vem de `feGaussianBlur` numa máscara SVG.
- **Spike obrigatório na fase 1:** validar o desempenho do SVG no Dioxus com mapas grandes (meta na seção 9). Se não aguentar, alternativas: canvas via `web-sys`/`eval`, ou renderizar tiles com tiny-skia e mostrar como imagens.

### Camada de persistência no cliente
O app acessa dados por um trait `Repository` (mapas, pastas, tags, assets):
- **Fase 1:** `LocalRepository`, com arquivos numa pasta de dados do app
- **Fase 2:** `RemoteRepository`, falando com o servidor

Trocar de um para o outro não muda o editor.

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
    exportable: bool,            // Notes é sempre false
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
- Textura com escala; rotação e deslocamento do padrão ficam para depois

**Paredes (`Walls`)**
- `Wall`: lista de pontos, aberta ou fechada, espessura, `Paint` (cor ou textura), estilo das juntas, e as suas aberturas (`Wall { openings }`)
- `Opening`: porta ou janela que **vive dentro da parede** (nunca solta; apagar a parede leva as aberturas)
  - segmento da parede e posição do centro ao longo dele (0.0–1.0), largura de 0,5 a 4 células
  - tipo (`Door` | `Window`); asset do sprite e espelhamento voltam em outro schema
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
- `Note`: posição, texto, ícone e cor. Só aparece no editor e **nunca é exportada**

---

## 5. Funcionalidades do editor

### Navegação
- Pan (botão do meio, espaço + arrastar), zoom com roda do mouse centrado no cursor
- "Enquadrar tudo" e "ir para a origem"
- Minimapa (desejável)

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
| Nota | Cria anotação do mestre |

### Snap
- Snap no grid liga/desliga (tecla segurada inverte temporariamente)
- Pontos de snap: cantos, centros e meios das bordas das células
- Ângulos de rotação em passos de 15° (opcional)

### Edição
- Copiar, colar, duplicar, agrupar/desagrupar, apagar
- Espelhar horizontal/vertical, trazer para frente/enviar para trás
- **Undo/redo** com padrão de comando (histórico de pelo menos 200 passos por sessão)

### Atalhos (iniciais)
`V` selecionar · `B` pincel · `G` preenchimento · `W` parede · `D` porta/janela · `O` objeto · `E` borracha · `Ctrl+Z` / `Ctrl+Y` · `Ctrl+C` / `Ctrl+V` / `Ctrl+D` · `Ctrl+G` agrupar · `Del` apagar · `#` mostrar/ocultar grid

### Salvamento
- **Autosave** com debounce (~2 s depois da última alteração) e ao fechar
- Indicador de estado: "salvo", "salvando…", "erro ao salvar"
- Rascunho local de segurança para não perder trabalho se o app fechar inesperadamente (não é modo offline)
- Controle de versão otimista (`doc_version`): se o mapa mudou em outro lugar, avisa em vez de sobrescrever

---

## 6. Bibliotecas

### Biblioteca de mapas
- Lista em grade com **miniaturas** (geradas pelo app ao salvar e enviadas ao servidor)
- **Pastas** (aninhadas) e **tags**, com busca por nome e tag
- Ações: abrir, renomear, mover, **duplicar como modelo**, apagar (vai para a lixeira)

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
- Mostra as dimensões finais em pixels e avisa quando a imagem fica muito grande (ex.: acima de 16.384 px de lado ou ~1 GB de memória)
- Feita **no app**, com o renderizador do `daidalos-core`, em segundo plano com barra de progresso
- Para usar no Lorkarium: salvar o arquivo e enviar manualmente

---

## 8. Servidor, usuários e dados (fase 2)

### Autenticação
- Usuário e senha com hash **Argon2id**
- Login devolve um **token de sessão opaco**. O servidor guarda só o hash do token, com expiração
- No app, o token fica no **cofre de credenciais do sistema** (crate `keyring`)
- Papéis: `admin` e `user`. Contas criadas pelo admin via CLI (`daidalos-server user create`). Cadastro aberto fica para o futuro
- Rate limit no login: 5 tentativas por minuto por IP + usuário; o 429 vai **sem** `Retry-After` e sem tempo no corpo (a interface nunca diz quando a espera acaba)

### Banco (PostgreSQL)

| Tabela | Campos principais |
|---|---|
| `users` | id, username, password_hash, role, created_at |
| `sessions` | id, user_id, token_hash, expires_at, created_at |
| `folders` | id, owner_id, parent_id, name |
| `maps` | id, owner_id, folder_id, name, document (**JSONB**), schema_version, doc_version, thumbnail_key, created_at, updated_at, deleted_at |
| `tags` / `map_tags` | tags do usuário e relação com mapas |
| `assets` | id, owner_id (nulo = pacote inicial), kind, name, s3_key, mime, width, height, content_hash, category, created_at |
| `asset_tags` | relação de tags com assets |

- Migrações com `sqlx migrate`
- O documento do mapa fica inteiro em JSONB e é validado pelo `schema_version`. Migrações de esquema do documento ficam no `daidalos-core`

### Storage (S3)
- Chaves: `assets/{owner}/{hash}.{ext}`, `thumbs/maps/{map_id}.webp`
- Uploads e downloads passam pelo servidor ou usam URLs pré-assinadas

### API (REST/JSON, esboço)
```
POST   /auth/login            POST /auth/logout          GET /me
GET    /maps?folder=&tag=&q=  POST /maps                 GET /maps/:id
PUT    /maps/:id              (com doc_version)          DELETE /maps/:id
POST   /maps/:id/duplicate    PUT /maps/:id/thumbnail
GET    /folders               POST /folders              PATCH/DELETE /folders/:id
GET    /assets?kind=&tag=&q=  POST /assets (upload)      GET /assets/:id/file
GET    /tags                  POST /tags
```

### Implantação
- `docker-compose.yml` com `server`, `postgres` e `minio`
- Configuração por variáveis de ambiente
- HTTPS via proxy reverso (Caddy ou Traefik)
- Backup: `pg_dump` + sincronização do bucket

---

## 9. Requisitos não funcionais

- **Desempenho do editor:** pan e zoom fluidos (~60 fps) com um mapa de 200×200 células, 3.000 objetos e 300 paredes
- **Plataformas:** Windows primeiro; Linux e macOS sem esforço extra, já que o Dioxus suporta os três
- **i18n:** textos via **Fluent** (`fluent`), PT-BR padrão e inglês depois
- **Qualidade:** `cargo fmt`, `clippy` sem avisos e testes no CI (GitHub Actions)
- **Testes:** unidade no core (geometria, comandos, serialização), golden tests da exportação e integração da API com Postgres em container
- **Interface:** tema **escuro único**, com cores em variáveis CSS (deixa um tema claro possível no futuro sem refazer nada)
- **Acessibilidade básica:** navegação por teclado nos painéis e contraste adequado

---

## 10. Fases

### Fase 0: Fundação
- Workspace Cargo com os quatro crates, CI, README
- Spike do viewport SVG no Dioxus (desempenho)

### Fase 1: MVP do editor (local)
- Canvas infinito, pan e zoom, grid configurável
- Camadas livres (criar, ordenar, ocultar, travar, opacidade)
- Chão: pintar célula, pincel e preenchimento
- Paredes livres com textura e snap
- Objetos: posicionar, mover, girar, escalar, espelhar, tingir, agrupar, duplicar
- Portas e janelas presas às paredes
- Anotações do mestre
- Undo/redo e autosave (em `LocalRepository`)
- Pacote `.daidalos`: importar e exportar mapas com seus assets
- Pacote inicial de assets + upload local
- Exportação PNG/JPG/WebP com pixels por célula e escolha de camadas/grid

### Fase 2: Servidor e bibliotecas
> Login e sessões foram adiantados para antes do MVP do editor — plano `2026-12-01-login-e-sessao`.

- Servidor Axum + Postgres + MinIO via Docker
- Login, sessões, CLI de admin
- `RemoteRepository`: mapas e assets no servidor
- Biblioteca de mapas com pastas, tags, miniaturas e duplicar como modelo
- Biblioteca de assets com categorias, tags e conjuntos de dispersão

### Fase 3: Ambientação
- Pincel de dispersão
- Camada de iluminação com sombras projetadas pelas paredes (portas bloqueiam luz, janelas deixam passar)

### Futuro
- Geração de assets com IA
- Histórico de versões do mapa
- Grid hexagonal
- Cadastro aberto e compartilhamento de mapas/assets
- Integração direta com o Lorkarium
- Modo offline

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
- Usos: backup, compartilhar mapas e levar os mapas da fase 1 para o servidor na fase 2

---

## 12. Em aberto

Nada por enquanto. Novas dúvidas entram aqui.
