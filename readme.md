# Retonr

Own the final expression.

Retonr is a local-first copy editor for AI-assisted and rough drafts. It makes
small, fidelity-gated edits toward your own voice while preserving claims,
quantities, structure, formatting, links, and protected terms. The lightest edit
tier (`touch-up`) is the default. Retonr validates or abstains and leaves the user
in charge.

Because edited prose reads less machine-like when stock AI phrasing is cut, that
effect is a byproduct of better editing, not the goal. Retonr does not target
detectors, offer watermark removal, erase provider records, prove human
authorship, or decide legal duties. See
[Editorial sovereignty and legal responsibility](docs/governance/editorial-sovereignty.md).

## Current status

Retonr is an early implementation, not a finished writing application. Milestone
0.1 technical evidence is complete, and reversible 0.2 implementation is active.

Today `retonr` validates supplied candidates (including multi-word-change tracking
and touch-up punctuation/case fidelity checks), runs model-free rewrite
transactions, inspects plain-text files, lints files and folders, proposes and
verifies deterministic lint fixes with `--fix-dry-run`, removes selected referral
parameters offline with `links clean`, administers local artifacts, and runs an
experimental read-only terminal UI (`tui`). Qualified local generation, profiles,
Markdown, DOCX, agents, and desktop UI remain pending; no model and runtime pair is
qualified.

The next delivery checkpoint is one qualified, clean-install Linux plain-text
rewrite that repeats offline. See [Development status](docs/development-status.md),
[Current state](docs/current-state.md), and the [Roadmap](docs/roadmap.md).

[![Retonr CLI help and a successful candidate check on Linux](docs/screenshots/cli-check-linux.png)](docs/screenshots/cli-check-linux.md)

## Run from source

Requires the Rust toolchain pinned in [rust-toolchain.toml](rust-toolchain.toml):

```console
cargo run --locked -p retonr-cli -- check fixtures/cli/source.txt fixtures/cli/candidate.txt
cargo run --locked -p retonr-cli -- lint draft.txt --fix-dry-run --format text
cargo run --locked -p rewrite-eval -- crates/eval/fixtures/core.json
cargo run --locked -p rewrite-eval -- --meaning-check
```

`check` enforces `touch-up` fidelity (punctuation and capitalization only, rejecting
meaning-altering boundary, comma, quote, and identifier-case flips). `rewrite`
refuses without a qualified local artifact and never starts a runtime. Full CLI
examples, `tui` usage, and offline `rewrite-eval` commands are in
[Current state](docs/current-state.md#run-from-source) and the
[Snapshot testing guide](docs/testing-snapshot.md).

## Installation and releases

No milestone installer exists yet. Unsigned development snapshots for hands-on
testing are published on
[GitHub releases](https://github.com/blisspixel/retonr/releases). Planned
installers and distribution gates are in [Installation and distribution](docs/distribution.md).

## Quality and verification

Local preflight uses standard Cargo, repository policy, and markdown lint checks;
CI also runs cross-platform builds, release artifacts, Linux isolation and fuzz
gates, `cargo deny`, `cargo audit`, and an 80 percent Rust line coverage floor.
See the full gate list in [Engineering quality](docs/quality.md#required-continuous-integration).

## Documentation

| Area | Document |
| --- | --- |
| Product thesis and exclusions | [Product definition](docs/product.md) |
| Speaker, marking, and legal boundary | [Editorial sovereignty](docs/governance/editorial-sovereignty.md) |
| Permanent boundaries | [Product and engineering invariants](docs/invariants.md) |
| Implemented CLI and contracts | [Current state](docs/current-state.md) |
| Runtime qualification path | [Development status](docs/development-status.md) |
| Components and trust boundaries | [Architecture](docs/architecture.md) |
| Design and control loop | [Product and interface design](docs/design.md) |
| Language and format preservation | [Language and format preservation](docs/language-and-format.md) |
| Model and runtime support | [Model and runtime support](docs/model-support.md) |
| Evaluation and qualification | [Evaluation](docs/evaluation.md) |
| Verification and coverage gates | [Engineering quality](docs/quality.md) |
| Snapshot testing walkthrough | [Testing a development snapshot](docs/testing-snapshot.md) |
| Security and privacy | [Security](docs/security.md) |
| Roadmaps and execution waves | [Roadmap](docs/roadmap.md) and [phase plans](docs/planning/README.md) |

Full index: [documentation index](docs/README.md).

## License

Source code is licensed under [Apache-2.0](LICENSE). Model and native runtime
artifacts require separate source, license, identity, and qualification records
before activation or distribution.
