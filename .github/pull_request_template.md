## O que muda

<!-- O que este PR faz e por quê. Cite a issue, se houver (Closes #…). -->

## Como testar

<!-- Os passos para ver a mudança funcionando e os testes que a provam. Avise de migração, env nova ou schema_version nova. -->

## Checklist

- [ ] Teste novo para cada função nova; regressão para cada bug corrigido
- [ ] `docs/context/` atualizado (rota, tipo da API, tabela, `MapDocument`, env ou estrutura que mudou)
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` e `cargo test --workspace` verdes
- [ ] Commits convencionais em português, assinados com `git commit -s` (DCO)
