# Fase 1 — Comando de duplicar camada

**Depende de:** nenhuma
**Arquivos:** `crates/core/src/commands/duplicate_layer.rs`, `crates/core/src/commands/mod.rs`

**Objetivo:** o comando de duplicar camada existe, copia o conteúdo com ids novos e desfaz em um passo.

1. `/testar crates/core/src/commands/duplicate_layer.rs "duplicar copia o conteúdo com ids novos, nomeia a cópia e desfaz em um passo"` → testes no `mod tests` do arquivo com os cenários: feliz: camada de objetos com 3 objetos → cópia logo acima, com os mesmos 3 objetos e ids diferentes; borda: já existe "Paredes (cópia)" → a nova se chama "Paredes (cópia 2)"; borda: camada travada → duplica, e a cópia nasce destravada; erro: id de camada que não existe → `CommandError::LayerNotFound` citando o id; undo: aplicar e desfazer → documento igual ao de antes (camada: core)
2. Rodar `cargo test -p daidalos-core commands::duplicate_layer` e confirmar que falha pelo `assert` (ou pelo `todo!()` do corpo), não por erro de compilação
3. Implementar em `crates/core/src/commands/duplicate_layer.rs` e registrar em `crates/core/src/commands/mod.rs`: o comando, a geração de ids pelo gerador recebido por parâmetro e o nome da cópia
4. Rodar `cargo test -p daidalos-core commands::duplicate_layer` e ver passar; refatorar se necessário; `cargo clippy --workspace --all-targets -- -D warnings` sem aviso novo; `cargo fmt --all --check`
5. Atualizar `docs/context/core.md`: o comando novo na lista de comandos
