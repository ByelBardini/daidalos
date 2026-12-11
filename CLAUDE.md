# CLAUDE.md

**YOU MUST** load @AGENTS.md at the start of every task before exploring or editing this repository. It defines stack, layout, the crate graph, the server layers (`routes`, `service`, `domain`, `repository`, `error`), the `docs/context/` area table, and where tests run. This file adds style, test commands, and agent behavior only. The product spec is `docs/spec.md`.

## Language

- Code identifiers, file, folder and crate names: English (`MapDocument`, `/maps`, `daidalos-core`).
- Docs (`docs/`), commit messages, plans, UI text (via i18n) and `.claude/` commands: pt-BR.

## Planning

- Plan only when asked. No code until told to proceed.
- Interview me on non-trivial features (3+ steps) before writing code.
- Max 5 files per refactor phase. Verify, get approval, then continue. If the user cannot reply, summarize completed work and pending steps, then stop—do not expand the phase unilaterally.

## Code Style

- Functions: 4–20 lines. Files: under 500 lines (the `#[cfg(test)]` module included). One responsibility each.
- Names: specific, unique. Avoid `data`, `handler`, `Manager`, `utils`, `helpers`. Prefer names that return <5 grep hits in the workspace.
- Types: explicit. Newtypes over bare primitives for domain values (`CellCoord`, `AssetId`, `PixelsPerCell`). No `as` casts that can truncate or wrap: use `TryFrom`/`From`.
- No `unwrap()`/`expect()`/`panic!` in production code. Allowed in tests and in `main` before the app starts; an invariant that truly cannot fail uses `expect("<why it cannot fail>")`.
- No `unsafe`. No duplication: extract shared logic. Rules used by both app and server live once, in `crates/core`.
- Early returns over nested ifs (`?`, `let … else`). Max 2 indentation levels.
- Error messages must include the offending value and the expected shape (`"pixels per cell must be 10..=400, got {value}"`). Libraries return `thiserror` enums; `anyhow` only in binaries (`main.rs`, `xtask`).

## Comments

- Default: no comments. Only write WHY, never WHAT.
- Don't strip existing comments on refactors — they carry intent.
- Doc comments (`///`) on public items: intent + one `# Examples` block that compiles as a doctest.
- Reference issue numbers/SHAs when a line exists due to a specific bug.

## Tests

- `cargo test --workspace` runs every crate (unit, `tests/` and doctests). One crate: `cargo test -p daidalos-<name>`; one test: `cargo test -p daidalos-<name> <test_name>`. Server integration tests need `DATABASE_URL` (recipe in `/testar`). `cargo clippy --workspace --all-targets -- -D warnings` is mandatory too.
- Every new function gets a test. Bug fixes get a regression test.
- Unit tests live in a `#[cfg(test)] mod tests` at the end of the file. When the file plus its tests would pass 500 lines, the tests move to a sibling `tests.rs` (`#[cfg(test)] mod tests;`). Cross-module and public-API tests go in `<crate>/tests/`; server integration (Axum router + real Postgres) in `server/tests/`.
- Mock external I/O with named fake structs that implement the port trait (`struct FakeClock`, `struct InMemoryMapRepository`), not inline closures or mocking macros.
- F.I.R.S.T: fast, independent, repeatable, self-validating, timely.
- Full guide (scenarios before coverage, red first, proof the test bites, regression, broken test): skill `/testar` in `.claude/skills/testar/`.

## Dependencies & Structure

- Inject via constructor/parameter (`struct MapsService<R: MapRepository>` or `Arc<dyn MapRepository>`). Never a global (`static`, `lazy_static`, `OnceLock` holding a client) outside the app's composition root.
- Wrap third-party libs behind a thin project-owned trait or module: `tiny-skia` only in `crates/core/src/render/`, image encoders (`image`, `webp`) only in `crates/core/src/export/`, SQLx only in `server/src/database/`, the `repository.rs` files and `app/src/services/local_library/`, `aws-sdk-s3` only in `server/src/infrastructure/storage/`, `argon2` only in `server/src/infrastructure/password/`, `cargo-packager-updater` only in `app/src/services/updates/`, Fluent only in `app/src/i18n/`.
- The crate graph is the architecture: `daidalos-core` ← `daidalos-api` ← (`daidalos-app`, `daidalos-server`). Never add an edge the other way, and app and server never depend on each other.
- `crates/core` is pure: no async runtime, no file system, no network, no clock, no global RNG. Time, ids and random seeds (the scatter brush) come in as parameters. `crates/api` depends only on `serde` and `daidalos-core`.
- Validate every input at the edge: API types use `#[serde(deny_unknown_fields)]` and a validating constructor or `TryFrom`; the server rejects before calling the service. Building a new server slice: skill `/desenvolver-server`.

## Server Rules

The server today has only accounts and login (the desktop app is local and does not call it); these rules bind it, including the future shared library.

- The requester's identity comes from the authenticated session (the `AuthUser` extractor), never from the payload.
- Every query of user data filters by the session's owner (`owner_id`). Another user's map answers `404`, never `403` (it does not leak existence).
- Saving a map checks `doc_version` (optimistic concurrency): a stale version is `409`, never a silent overwrite.
- Persist before confirming: the response is sent only after the write committed.

## Formatting & Logging

- Use `rustfmt` (`cargo fmt --all`; `cargo fmt --all --check` in CI). Don't discuss style beyond that.
- Logging through `tracing`: structured JSON in the server, never `println!`/`eprintln!`/`dbg!` outside `xtask` and CLI output.

## Agent Behavior

- **Always** read the relevant `docs/context/<area>.md` **before** opening any source file. This is the primary way to understand the domain — reading source first wastes tokens and misses intent. No doc for the area yet: read the matching section of `docs/spec.md`.
- Big areas are a **hub + subfolder**: `docs/context/<area>.md` is the index, `docs/context/<area>/*.md` the detail. Read the hub, then open only the sub-file the task needs — never the whole folder.
- After any change that affects the API, the map document schema, the data model, env vars, or repo structure: update the corresponding `docs/context/<area>.md` (and its row in the AGENTS.md table for new areas). The doc is the source of truth for future tasks.
- Changing `MapDocument` or anything serialized in a `.daidalos` file: bump `schema_version` and add the migration in `crates/core` (spec §4, §11). Old files must keep opening.
- Re-read files before editing after 10+ messages (compaction risk).
- Files >500 LOC: read in chunks with offset/limit.
- Context docs have a ceiling: **200 lines and 25 KB**. Split what goes past it into the area subfolder and add the line to the hub index.
- On rename/signature change: grep for calls, types, `use` paths and re-exports (`pub use`) across every crate. Let `cargo check --workspace` confirm.
- Never delete a file without verifying no references exist.
- If a fix fails twice: stop, re-read the full section, state the wrong assumption.
- After correction: log the pattern in the "Armadilhas" section of the relevant area — `docs/context/<area>/armadilhas*.md` when the area has a subfolder, otherwise the section in `docs/context/<area>.md`.
- Dioxus, Axum, SQLx and tiny-skia move fast: check the docs for the version in `Cargo.lock` (docs.rs, context7) before using an API from memory.
- NEVER add yourself as commit co-author: no `Co-Authored-By`, no "Generated with Claude Code" lines in commits or PRs.
- "yes" / "do it" / "push" → execute. Don't restate the plan.
- Work from raw error data. If no output provided, ask for it.
