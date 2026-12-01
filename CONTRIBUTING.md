# Contribuindo com o Daidalos

Obrigado pelo interesse! O Daidalos é open source: issues, sugestões e pull requests são bem-vindos.

## Antes de começar

- O que o produto é e o que está planejado: [docs/spec.md](docs/spec.md).
- Stack, layout do repositório, grafo de crates e camadas do server: [AGENTS.md](AGENTS.md).
- Estilo de código, testes e regras de trabalho, para gente e para agente de IA: [CLAUDE.md](CLAUDE.md).
- O detalhe de cada área (rotas, tabelas, documento do mapa, armadilhas): [docs/context/](docs/context/). Leia o arquivo da área antes de mexer no código dela e atualize-o junto com a mudança.
- Mudança grande ou que mexe no produto? Abra uma issue de sugestão antes, para combinarmos o caminho.

## Ambiente

Pré-requisitos, instalação das ferramentas (`dx`, `sqlx-cli`, `cargo-machete`) e os comandos do dia a dia estão no [README](README.md#ambiente-de-desenvolvimento).

## Pull requests

1. Crie uma branch a partir da `main`.
2. Escreva o teste antes ou junto com o código (no `#[cfg(test)] mod tests` do arquivo, ou em `<crate>/tests/`).
3. Antes de abrir o PR, rode o mesmo portão do CI:

   ```sh
   cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && cargo machete
   ```

4. Commits no padrão convencional, em português: `feat(editor): …`, `fix(server): …`, `docs(context): …`.
5. Preencha o modelo do PR: o que muda, como testar e os docs atualizados.

## Licença das contribuições e DCO

A contribuição entra sob a licença do repositório, **MIT** (veja o [LICENSE](LICENSE)).

Assine cada commit com o [Developer Certificate of Origin 1.1](https://developercertificate.org/), declarando que você tem o direito de enviar aquele código sob essa licença:

```sh
git commit -s -m "feat(editor): …"
```

O `-s` acrescenta a linha `Signed-off-by: Seu Nome <seu@email>` ao commit. Nenhum robô bloqueia o PR por isso, mas pedimos que todo commit a tenha.

## O que não aceitamos

- Mudanças no nome ou na identidade visual do Daidalos sem conversa prévia.
- Texturas, objetos ou outros assets de terceiros sem licença clara. O pacote inicial aceita só **CC0**, com a origem registrada em `app/assets/CREDITS.md`.
- Código que contorne a autenticação ou o isolamento dos dados de cada usuário no servidor.

## Falhas de segurança

Não abra issue pública: siga a [política de segurança](SECURITY.md).

## Conduta

Quem participa segue o [Código de Conduta](CODE_OF_CONDUCT.md).
