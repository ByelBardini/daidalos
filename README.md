<p align="center">
  <img src="app/assets/brand/png/daidalos-lockup.png" alt="Daidalos" width="420">
</p>

# Daidalos

O Daidalos é um **app desktop** para montar mapas de batalha em grid para RPG. O mestre pinta o chão, desenha paredes, posiciona objetos de uma biblioteca e organiza tudo em camadas, e os mapas ficam numa biblioteca com pastas, tags e lixeira.

Funciona **inteiro no seu computador**: sem conta, sem servidor, nada enviado para a nuvem. A internet só é usada para procurar atualização.

> **Estado:** em construção, nas versões `0.x`.

## Instalar (Windows)

1. Baixe o `DaidalosApp_<versão>_x64-setup.exe` na [release mais recente](https://github.com/ByelBardini/daidalos/releases/latest).
2. Rode o instalador. Como ele não tem certificado de assinatura de código, o Windows pode mostrar **"O Windows protegeu o computador"**: clique em **Mais informações** e depois em **Executar assim mesmo**. Faça isso só com o arquivo baixado deste repositório.
3. Instale. É só para o seu usuário, sem pedir administrador. Se faltar o WebView2 no computador, o instalador baixa.

### Atualizações

Quando abre, o Daidalos procura uma versão nova. Havendo, a biblioteca mostra o aviso com **Atualizar agora** ou **Depois**. Em "Atualizar agora" o app baixa, confere a assinatura, fecha, instala e abre de novo. Os mapas ficam como estão.

### Conectar ao Claude

Ligado ao Daidalos, o Claude cria, edita, vê e exporta os mapas da sua biblioteca a partir de um pedido em conversa. Funciona com o **Claude Desktop** e o **Claude Code** no mesmo computador (não pelo celular nem pelo site), com o Daidalos instalado.

1. No Daidalos, na biblioteca, clique em **Conectar ao Claude**, no painel da esquerda.
2. Ligue o Claude que você usa:
   - **Claude Code:** **Copiar comando**, cole no terminal e rode uma vez. O comando é `claude mcp add --scope user daidalos -- "<caminho do daidalos-app.exe>" --mcp`.
   - **Claude Desktop:** **Copiar configuração**; no Claude, vá em **Configurações → Desenvolvedor → Editar configuração**, cole no arquivo e reabra o Claude. Se o arquivo já tiver `mcpServers`, acrescente só o bloco `daidalos`.
3. Peça o mapa em conversa. Por exemplo: "crie um mapa de uma cripta com duas salas, porta entre elas e uma tocha, e me mostre".

O Daidalos não precisa estar aberto. Aberto, ele redesenha sozinho o que o Claude grava, sem trocar de tela. Se você e o Claude mexerem no mesmo mapa ao mesmo tempo, o app avisa do conflito em vez de sobrescrever.

O que saber antes:

- O Claude não apaga de vez: mapas e pastas vão para a lixeira.
- As imagens exportadas saem em `Imagens\Daidalos`, sem sobrescrever arquivo que já existe.
- O `Ctrl+Z` do app não desfaz o que o Claude fez; peça a ele para desfazer.
- A atualização ou a desinstalação do Daidalos encerra a ligação: reabra o Claude depois.

### Onde ficam os seus dados

Tudo em `%APPDATA%\daidalos` (cole esse caminho na barra do Explorador de Arquivos):

| Item | O que é |
| ---- | ------- |
| `library.db` | Mapas, pastas, tags e lixeira |
| `textures\` | Texturas que você enviou |
| `objects\` | Objetos que você importou |

**Backup:** feche o Daidalos e copie a pasta `daidalos` inteira para outro lugar. Para restaurar, ou levar para outro computador, instale o app, feche-o e coloque a cópia no lugar da pasta.

**Desinstalar** (em "Aplicativos instalados") mantém os dados. Eles só são apagados se você marcar "Apagar também meus mapas, texturas e objetos".

## Ambiente de desenvolvimento

Tudo em Rust: o app em [Dioxus](https://dioxuslabs.com/) (desktop) com SQLite, e um servidor em [Axum](https://github.com/tokio-rs/axum) com PostgreSQL, hoje só com contas e login, que é a base de uma futura biblioteca compartilhada. A especificação está em [`docs/spec.md`](docs/spec.md); a arquitetura e o layout do repositório, no [`AGENTS.md`](AGENTS.md).

### Pré-requisitos

- **Rust 1.99 ou mais novo** (`rustup`, toolchain estável, com `clippy` e `rustfmt`).
- **Windows:** o WebView2 (já vem no Windows 11; no 10, instale o [Evergreen Runtime](https://developer.microsoft.com/microsoft-edge/webview2/)).
- **Linux:** as bibliotecas do webview, as mesmas do CI:

  ```sh
  sudo apt-get install -y libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev libxdo-dev libssl-dev
  ```

- **Docker** com Compose, só para o servidor e os testes dele.

### Ferramentas

```sh
cargo install dioxus-cli --version ^0.7 --locked
cargo install cargo-machete --locked
cargo install sqlx-cli --version ^0.9 --no-default-features --features rustls,postgres --locked
```

São o `dx` (CLI do Dioxus), o `cargo machete` (dependência sem uso) e o `sqlx` (migrações do servidor).

### Rodando o app

```sh
cargo xtask dev
```

Roda o `dx serve`. Não há banco, storage nem API para subir. O app em desenvolvimento usa a mesma pasta de dados do app instalado (`%APPDATA%\daidalos` no Windows) e não procura atualização.

### Rodando o servidor

Copie o `.env.example` para `.env`, troque o `DAIDALOS_ADMIN_PASSWORD` e:

```sh
docker compose -f infra/compose/compose.yaml up -d
cargo run -p daidalos-server
```

Para derrubar os containers: `docker compose -f infra/compose/compose.yaml down`.

### Comandos

| Comando | O que faz |
| ------- | --------- |
| `cargo build --workspace` · `cargo check --workspace` | Compila (ou só confere) todos os crates |
| `cargo test --workspace` | Unit, `tests/` e doctests de todos os crates (os do servidor pedem `DATABASE_URL`) |
| `cargo test -p daidalos-<crate>` · `cargo test -p daidalos-<crate> <nome>` | Um crate · um teste |
| `cargo clippy --workspace --all-targets -- -D warnings` | Lints do projeto (níveis no `Cargo.toml`, limites nos `clippy.toml`) |
| `cargo fmt --all` · `cargo fmt --all --check` | Formata · confere a formatação |
| `cargo machete` | Acusa dependência declarada e sem uso |
| `dx serve -p daidalos-app` · `cargo xtask dev` | O app desktop em desenvolvimento |
| `dx bundle -p daidalos-app --release --package-types nsis` | O instalador do Windows |
| `docker compose -f infra/compose/compose.yaml up -d` | Postgres e Garage (S3) de desenvolvimento do servidor |
| `cargo run -p daidalos-server` | A API |
| `sqlx migrate run --source server/migrations` | Aplica as migrações do servidor no `DATABASE_URL` |
| `cargo run -p daidalos-server -- user create <usuário> [--admin]` | Cria uma conta no servidor (pede a senha duas vezes, sem eco) |
| `cargo xtask` | Lista as ferramentas do repositório (`cargo xtask <tarefa>`) |

Antes de abrir um PR, rode o portão do CI:

```sh
cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && cargo machete
```

### Releases

Cada merge na `main` com commit `feat`, `fix`, `perf` ou breaking publica o instalador nos releases sozinho. O fluxo, os segredos e o que fazer quando uma release para no meio estão em [`docs/context/infra.md`](docs/context/infra.md).

Como contribuir: [`CONTRIBUTING.md`](CONTRIBUTING.md).

## Licença

[MIT](LICENSE).
