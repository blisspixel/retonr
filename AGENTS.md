# Retonr

Retonr is a local-first, offline-after-setup copy editor for AI-assisted and rough drafts. It serves writers and scriptable workflows that want small, fidelity-gated copy edits in the speaker's own voice while preserving facts, quantities, structure, formatting, links, and protected terms. Fidelity always dominates style, unsupported content abstains rather than mutating silently, and Retonr never targets detectors, offers watermark removal, or claims probabilistic semantic checks provide formal guarantees. See [readme.md](readme.md) and [docs/roadmap.md](docs/roadmap.md).

## Layout and seams

- Workspace crates under `crates/`: `rewrite-types` (versioned contracts), `rewrite-text-adapter` (plain-text parsing and byte-preserving reassembly), `rewrite-engine` (protection, deterministic validation, editorial lint), `rewrite-grounded` (grounded strategy), `rewrite-inference` (provider-neutral ports), `rewrite-model` and `rewrite-model-store` (SQLite artifact and qualification persistence), `rewrite-ollama` and `rewrite-ollama-package` (Ollama transport and package review), `rewrite-runtime-isolation`, `rewrite-runtime-attestor`, and `rewrite-runtime-source-builder` (Linux isolation and controlled build), `rewrite-app` (shared application services), `rewrite-eval` (evaluation and qualification suites), and `retonr-cli` (CLI and experimental read-only TUI).
- Sources of truth: [readme.md](readme.md), [docs/current-state.md](docs/current-state.md), [docs/roadmap.md](docs/roadmap.md), [docs/invariants.md](docs/invariants.md), and [Cargo.lock](Cargo.lock). Source, tests, and lockfiles outrank prose.
- Agent scratch directory: `scratch/` (gitignored).

<!-- markdownlint-disable MD022 MD032 -->
<!-- agent-baseline v1. Shared across repositories. Edit the canonical copy, not this block. -->
## Working agreements

### Start tidy, stop tidy
Work here may come from several agent tools, and sessions can end partway through a task.
- **Check first.** Before new work, run `git fetch --prune`, then check `git worktree list`, local and remote branches, and open PRs. Finish, merge or park leftover work instead of starting a parallel attempt. Squash merges hide merged work from ancestry, so check PR state, not only `git branch --merged`.
- **Checkpoint and hand off.** Commit and push at meaningful checkpoints. Before stopping, leave a short handoff note in the PR or commit message saying what is done and what is next.
- **Keep the tree clean.** Fixtures, scratch scripts, logs and generated output go only in the designated test or temp locations or this repository's gitignored agent scratch directory. Remove scratch artifacts before finishing.
- **Leave no orphans.** Merge promptly, delete merged branches, and close finished PRs and issues. Remove a worktree or branch only once its work is merged or pushed, never with `--force`. Run `git worktree prune` for entries whose directories are gone.
- **Goal state.** One `main` with CI passing. Never leave `main` red or work stranded on a side branch.
- **Ask when unclear.** If it is unclear whether leftover work should be finished, kept or removed, stop and ask instead of guessing.

### Evidence over assertion
- Done means the repository's own checks pass on the exact revision and the evidence matches the claim: a test, a smoke run, a measurement. Say which commands ran and what they showed.
- The author of a change never certifies its own work. Tests you wrote or changed are judged by CI or an independent reviewer, not by your summary.
- Never weaken, skip or delete a check, test or lint rule to get green. Fix the root cause, or stop and report.

### Stay current
- Use the latest stable release of dependencies, toolchains, actions and base images. Pins and lockfiles exist for reproducibility and are bumped by automation; they are never a reason to stay on an old version.
- Never downgrade or pin back to make CI pass. A hold needs a reason, a linked upstream issue and an expiry date, and is tracked as debt.
- Fix security advisories by updating.

### Privacy, spend and CI
- Privacy first: no telemetry, analytics or phone-home code. Network calls only for the product's stated purpose.
- No paid service calls, cloud resources or new spend without the owner's explicit approval. Add a dependency only with a stated need.
- Private repositories run CI only on the self-hosted runners, with no hosted fallback. Public repositories never use self-hosted runners.
- Never cancel CI runs, and never set `cancel-in-progress: true`.

### Writing and attribution
- No AI or tool attribution anywhere: no `Co-authored-by` trailer naming a tool, model or bot, no "Generated with" lines, and no tool names as credit in commits, PRs, issues, release notes, comments or docs.
- No em dashes, en dashes or emoji in anything written to the repository or forge.
- Instruction files name no individuals. Say "the owner" or "the maintainer".
<!-- end agent-baseline v1 -->
<!-- markdownlint-enable MD022 MD032 -->

## Verify

Run the local verification commands matching [quality.yml](.github/workflows/quality.yml):

```console
cargo fmt --check
cargo check --locked --workspace --all-targets --all-features
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo test --locked --workspace --all-features
cargo test --locked --workspace --all-features --doc
cargo doc --locked --workspace --all-features --no-deps
cargo build --locked --workspace --all-features --release
./scripts/check-repository.ps1
npm ci --ignore-scripts
npm run lint:markdown
python3 scripts/tests/third_party_notices.py
```

Set `RUSTDOCFLAGS=-D warnings` for `cargo doc`. CI also runs `cargo nextest run --locked --workspace --all-features --no-fail-fast`, `cargo deny check`, `cargo audit`, fuzz smoke tests, Linux network and native-isolation gates, and `cargo llvm-cov report --fail-under-lines 80`.

Toolchain: pinned in [rust-toolchain.toml](rust-toolchain.toml). Do not restate the version here.

## Repository gates

- Keep user-facing language direct, precise, and professional.
- Maintain at least 80 percent implemented Rust line coverage in CI and treat compiler, Clippy, and rustdoc warnings as errors.
- Keep production Rust source files at or under 500 effective lines (`scripts/check-repository.ps1`), and keep unsafe code confined to the single retained exec block in `crates/runtime-isolation/src/platform/linux_fd_exec.rs`.
- Prefer small, explicit interfaces and deterministic validation at trust boundaries; add a minimized regression fixture for every fixed fidelity or structure-preservation defect.
- Follow the execution-wave dependency order in [docs/roadmap.md](docs/roadmap.md); do not start paste, profiles, Markdown, DOCX, desktop, or PPTX in place of wave 10.
- Keep all GitHub Actions pinned to full 40-character commit SHAs (`scripts/check-repository.ps1`).
- Fix relevant defects found while working instead of only documenting them, and update [docs/current-state.md](docs/current-state.md) only with verified implemented behavior.

## Deeper docs

- [Current state](docs/current-state.md)
- [Product and engineering invariants](docs/invariants.md)
- [Engineering quality standard](docs/quality.md)
- [Architecture](docs/architecture.md)
- [Phase execution plans](docs/planning/README.md)
