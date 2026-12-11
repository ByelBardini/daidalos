# Fase 2 — Botão no painel de camadas

**Depende de:** 1
**Arquivos:** `app/src/editor/frame/layers_panel.rs`, `app/src/i18n/pt-BR/editor.ftl`

**Objetivo:** o painel de camadas mostra o botão "Duplicar" e ele dispara o comando do core, pelas telas aprovadas.

1. `/testar app/src/editor/frame/layers_panel.rs "o botão duplicar aparece em cada camada e gera o comando de duplicar"` → testes no `mod tests` do arquivo com os cenários: o painel com duas camadas renderiza dois botões "Duplicar" com `aria-label` citando o nome da camada (componente, por `dioxus-ssr`); a ação do botão produz o comando de duplicar com o id da camada certa (sem UI); camada travada → o botão continua disponível (componente)
2. Rodar `cargo test -p daidalos-app editor::layers_panel` e confirmar que falha pelo `assert`
3. Implementar em `app/src/editor/frame/layers_panel.rs`: o botão pelas telas do README (seção Telas), com o texto em `app/src/i18n/pt-BR/editor.ftl` e as variáveis do tema, pelo `docs/context/app/interface.md`
4. Rodar o teste e ver passar; refatorar se necessário; `cargo clippy --workspace --all-targets -- -D warnings` sem aviso novo; `cargo fmt --all --check`
5. Atualizar `docs/context/editor.md`: o botão novo e o comando que ele dispara
