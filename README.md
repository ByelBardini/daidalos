<p align="center">
  <img src="app/assets/brand/png/daidalos-lockup.png" alt="Daidalos" width="420">
</p>

# Daidalos

O Daidalos é um **app desktop** para montar mapas de batalha em grid para RPG. O mestre pinta o chão, desenha paredes, posiciona objetos de uma biblioteca e organiza tudo em camadas. No fim, exporta uma imagem (PNG, JPG ou WebP) pronta para os jogadores usarem numa mesa virtual.

Os mapas e os assets ficam num **servidor próprio** (hospedado numa VPS), com login. Assim a biblioteca de mapas e de objetos é a mesma em qualquer máquina.

Tudo em Rust: o app em [Dioxus](https://dioxuslabs.com/) (desktop), o servidor em [Axum](https://github.com/tokio-rs/axum) com PostgreSQL e S3. A especificação está em [`docs/spec.md`](docs/spec.md); a arquitetura e o layout do repositório, no [`AGENTS.md`](AGENTS.md).

> **Estado:** em construção. O workspace existe; as telas e o servidor nascem fase a fase (spec §10).

## Ambiente de desenvolvimento

### Pré-requisitos

- **Rust 1.99 ou mais novo** (`rustup`, toolchain estável, com `clippy` e `rustfmt`).
- **Docker** com Compose, para o Postgres e o Garage (S3) de desenvolvimento.
- **Windows:** o WebView2 (já vem no Windows 11; no 10, instale o [Evergreen Runtime](https://developer.microsoft.com/microsoft-edge/webview2/)).
- **Linux:** as bibliotecas do webview, as mesmas do CI:

  ```sh
  sudo apt-get install -y libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev libxdo-dev libssl-dev
  ```

### Ferramentas

```sh
cargo install dioxus-cli --version ^0.7 --locked
cargo install sqlx-cli --version ^0.9 --no-default-features --features rustls,postgres --locked
cargo install cargo-machete --locked
```

São o `dx` (CLI do Dioxus), o `sqlx` (migrações) e o `cargo machete` (dependência sem uso).

### Rodando em desenvolvimento

```sh
cargo xtask dev
```

Sobe tudo de uma vez:

1. Cria o `.env` a partir do `.env.example`, se ele ainda não existe. Troque o `DAIDALOS_ADMIN_PASSWORD`.
2. Liga o Postgres (porta 5433) e o Garage pelo Compose.
3. Compila e liga a API na porta 8790, com o log em `target/dev/server.log`.
4. Abre o app com `dx serve`.

Ao fechar o app (ou Ctrl+C), a API também para, mas os containers continuam de pé. Para derrubá-los: `docker compose -f infra/compose/compose.yaml down`.

Para rodar cada parte num terminal separado: `docker compose -f infra/compose/compose.yaml up -d`, depois `cargo run -p daidalos-server` e `dx serve -p daidalos-app`.

### Comandos

| Comando | O que faz |
| ------- | --------- |
| `cargo build --workspace` · `cargo check --workspace` | Compila (ou só confere) todos os crates |
| `cargo test --workspace` | Unit, `tests/` e doctests de todos os crates |
| `cargo test -p daidalos-<crate>` · `cargo test -p daidalos-<crate> <nome>` | Um crate · um teste |
| `cargo clippy --workspace --all-targets -- -D warnings` | Lints do projeto (níveis no `Cargo.toml`, limites nos `clippy.toml`) |
| `cargo fmt --all` · `cargo fmt --all --check` | Formata · confere a formatação |
| `cargo machete` | Acusa dependência declarada e sem uso |
| `dx serve -p daidalos-app` | O app desktop em desenvolvimento |
| `docker compose -f infra/compose/compose.yaml up -d` | Postgres e Garage (S3) de desenvolvimento |
| `cargo run -p daidalos-server` | A API |
| `sqlx migrate run --source server/migrations` | Aplica as migrações no `DATABASE_URL` |
| `cargo xtask dev` | Postgres, Garage, a API e o app de uma vez |
| `cargo run -p daidalos-server -- user create <usuário> [--admin]` | Cria uma conta (pede a senha duas vezes, sem eco) |
| `cargo xtask` | Lista as ferramentas do repositório (`cargo xtask <tarefa>`) |

Antes de abrir um PR, rode o portão do CI:

```sh
cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && cargo machete
```

Como contribuir: [`CONTRIBUTING.md`](CONTRIBUTING.md).

## Licença

[MIT](LICENSE).
