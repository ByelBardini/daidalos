## O que muda

<!-- O que este PR faz e por quê. Cite a issue, se houver (Closes #…). -->

## Como testar

<!-- Os passos para ver a mudança funcionando e os testes que a provam. Avise de migração (do server ou do banco local, em app/migrations/), env nova ou schema_version nova. -->

## Checklist

- [ ] Teste novo para cada função nova; regressão para cada bug corrigido
- [ ] `docs/context/` atualizado (tipo da API, tabela, rota, `MapDocument`, env ou estrutura que mudou)
- [ ] `cargo fmt --all --check` verde (Clippy e testes rodam no pipeline)
- [ ] Commits convencionais em português, assinados com `git commit -s` (DCO)
- [ ] Tipo dos commits conferido: `feat`, `fix`, `perf` ou breaking publicam uma versão do app ao entrar na `main`
