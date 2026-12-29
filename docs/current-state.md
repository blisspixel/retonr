# Current implementation state

## Checkpoint

The public repository completed the milestone 0.1 technical evidence and is
implementing milestone 0.2 under the `Retonr` project identity. 0.1 is not a tagged
milestone release; INV-Q04 applies from the first completed 0.2 closeout. External
contracts remain provisional. Public source availability does not freeze package,
protocol, or stored-data contracts.

Plain-text checks reject a candidate that adds or lengthens a retained invisible
run, including tag characters and variation selectors. Those runs may still be
kept or removed. A source that already contains a hard control, bidi mark, or
zero-width joiner stays byte-identical. A `semantic_uncertain` abstention names
the first changed literal token as a line and column and does not echo the token.
The check report and receipt schema 2 add `semantic_note` for that abstention:
touch-up still accepts punctuation and capitalization only, so removing or
replacing a word, including a lint-flagged residue span, stays an abstention.
Editorial lint matches the collocation `delves into` and a sentence-final
`Let's dive in` or `lets dive in`. Past-tense `delved into`, a bare `dive into`,
and `dive in` followed by another word stay unmatched.
JSON errors for an unreadable input include `input_role`, and selected policy
refusals include a stable `reason`. `retonr inspect` counts tag characters on
their own, and opt-in `--locate` and `--decode-tags` report positions and an
escaped tag mapping without source text. Inspect also counts protected http(s)
URLs and names listed query parameters without fetching or printing the URLs.
`retonr links clean` is a separate offline copy and is not part of check or
rewrite. `retonr check --receipt` writes a separate JSON file for one document.
It records digests, the edit level, and the change share, and it is not an
authorship certificate. A clean inspect result states that statistical watermarks in word choice
can still exist, and that a light-touch edit
is not a provider-mark removal operation. The deterministic evaluation suite
contains 74 cases. This does not admit a runtime or widen production approval.

## Implemented

### Run from source

The workspace pins Rust in [rust-toolchain.toml](../rust-toolchain.toml). From the
repository root:

```console
cargo run --locked -p retonr-cli -- check fixtures/cli/source.txt fixtures/cli/candidate.txt
cargo run --locked -p retonr-cli -- check original.txt - -o checked.txt
cargo run --locked -p retonr-cli -- check original.txt candidate.txt --edit-level voice-pass --max-chars 280 --max-expansion-pct 8
cargo run --locked -p retonr-cli -- check originals/ candidates/ --recursive --dry-run --fail-on-abstain
cargo run --locked -p retonr-cli -- lint draft.txt --format text
cargo run --locked -p retonr-cli -- lint draft.txt --candidate candidate.txt --fail-on-findings
cargo run --locked -p retonr-cli -- lint draft.txt --fix-dry-run --format text
cargo run --locked -p retonr-cli -- lint draft.txt --fix-dry-run -o cleaned.txt
cargo run --locked -p retonr-cli -- lint drafts/ --recursive --fail-on-findings
cargo run --locked -p retonr-cli -- tui draft.txt --candidate candidate.txt --protect Acme
cargo run --locked -p retonr-cli -- tui draft.txt --plain --format json
cargo run --locked -p retonr-cli -- tui drafts/ --candidate candidates/ --recursive
cargo run --locked -p retonr-cli -- tui drafts/ --recursive --document notes/draft.txt --plain --format json
cargo run --locked -p retonr-cli -- inspect fixtures/cli/source.txt
cargo run --locked -p retonr-cli -- doctor
cargo run --locked -p retonr-cli -- model --help
cargo run --locked -p rewrite-eval -- crates/eval/fixtures/core.json
cargo run --locked -p rewrite-eval -- --meaning-check
cargo run --locked -p rewrite-eval -- --scope-check
cargo run --locked -p rewrite-eval -- --redundant-explanation-check
cargo run --locked -p rewrite-eval -- --lint-corpus crates/eval/fixtures/editorial_slop_v1.json
cargo run --locked -p rewrite-eval -- --lint-writing-samples crates/eval/fixtures/writing_samples/licensed_pre_ai_human_v1.json
cargo run --locked -p rewrite-eval -- --lint-writing-samples crates/eval/fixtures/writing_samples/licensed_pre_ai_human_v1.json --max-rate-per-10k 1.0
cargo run --locked -p rewrite-eval -- --lint-controls manifest.json --controls-dir controls/ --max-rate-per-10k 1.0 --compare-lint-controls baseline-report.json
cargo run --locked -p rewrite-eval -- --lint draft.txt
```

### Model-free fidelity, lint, and offline evaluation advances

The following deterministic, model-free improvements are implemented and verified
without changing model or runtime qualification status:

- **Multi-word-change alignment (`check`)**: When literal touch-up abstains with
  `semantic_uncertain`, bounded Myers token alignment (`MAX_EDIT_DISTANCE = 512`,
  `MAX_WORK_STEPS = 8_000_000`) locates all differing word spans (substitution,
  missing, added, and strict identical-run `moved` tokens) rather than stopping at
  the first mismatch. `GateEvidenceDetails::SpanFailures` records up to 32 span
  failures along with `total_failures` and `alignment_truncated` for oversized edits.
  Replay across all 59 reference revisions in the 5 checked-in `editorial_*.json`
  corpora yields 2 punctuation/emoji-only rewrites, 17 `protected_value_changed`
  abstentions, and 40 `semantic_uncertain` abstentions locating all 90 word changes
  with zero truncations.
- **Offline context-aware redundant-explanation review harness**
  ([#195](https://github.com/blisspixel/retonr/issues/195)).
  Run `cargo run --locked -p rewrite-eval -- --redundant-explanation-check`
  offline. Evaluates 24 original synthetic passages across three registers
  (`report`, `email`, and `fiction`, 8 passages per register) covering matched
  cases `(a)` redundant explanations (6 positives: 3 cue-led restatements and 3
  cue-free restatements), `(b)` necessary qualifications or counterexamples,
  `(c)` intentional refrains or comedic timing, `(d)` required recaps for a
  separate audience, `(e)` quoted or attributed language, clean narrative
  exposition, and technical definitions (18 matched negative controls), with
  author identity excluded from all labels. Compares unchanged source, today's
  exact deterministic lint (`repeated_conclusion`: 0/6 positives caught because
  context-aware restatements lack `in conclusion` openers), and an
  observation-only linked-span review observer (`authority:
  "provisional_review_only"`, `action: "retain_or_review"`), which achieves 6/6
  genuinely useful findings (`10,000` bps precision and recall), 0/18 false
  alarms across all three registers, 0 unsupported spans (every finding links
  two exact non-overlapping UTF-8 source spans with brief applicability), 0
  authority violations, and bit-identical content-free JSON across `--workers 1`
  and `--workers 4`. Default lint, literal touch-up gates, author structure,
  and edit authority remain unchanged, and independent human review for clarity
  and voice preservation remains pending.
- **Scope regression fixtures and offline counterfactual scope harness**
  ([#202](https://github.com/blisspixel/retonr/issues/202)).
  Run `cargo test --locked -p rewrite-engine scope_moves` or
  `cargo run --locked -p rewrite-eval -- --scope-check` offline. Ten
  two-clause templates move `only`, `unless`, `except`, `at least`, or
  `no later than` between actions while keeping every word, carrying
  structured `(actor, action, time)` answer keys, pre-scoring second-reader
  ambiguity exclusion, and a fixture-level development/holdout split
  (5 development, 5 holdout; 1 per family) applied before expanding two actors
  and five times into 100 paired probes (200 decisions: 100 meaning-changing
  scope moves and 100 harmless final-period copy controls). On these 100
  paired probes, literal touch-up (`RewriteMode::Literal`) records 0 harmful
  auto-accepts, 0 harmless edits blocked, and 100 `SemanticUncertain`
  abstentions on scope moves; non-literal bag-level `check_meaning_invariants`
  paired with `NaiveSurfaceSimilarityDecoyEvaluator` records 100/100 harmful
  auto-accepts across all 5 families because every protected word survives; an
  observation-only clause-local anchor probe (`authority: "observation_only"`,
  0 authority violations) records 0 harmful auto-accepts and 0 harmless edits
  blocked, flags the single-clause `"Only Ana may cancel after noon"` shift,
  and returns `unanchored_or_out_of_grammar` outside its narrow tracked
  grammar; and a trivial always-review baseline is explicitly rejected for
  blocking 100/100 harmless edits. Counting each qualifier family once yields
  a 45.07% one-sided 95% upper bound (`n = 5`, `insufficient_evidence`;
  25.89% across `n = 10` underlying fixtures, `insufficient_evidence`). Output
  is content-free and bit-identical across `--workers 1` and `--workers 4`.
  These related templates test leverage per authored fixture rather than a
  tenfold quality claim, do not measure accuracy on general prose, do not
  promote a new production gate, and do not replace independent human
  second-reader review of the answer keys.
- **Optional contextual diff excerpts and inline word-level anchoring for long unwrapped lines**
  ([#204](https://github.com/blisspixel/retonr/issues/204)).
  `retonr check --diff` and `retonr rewrite --diff` preserve their default
  complete-line escaped output contract (`--diff-context full`). Opt-in,
  display-only `--diff-context fixed|sentence|inline` views show a +/-80
  character fixed-width excerpt (`fixed`), the enclosing sentence plus one
  immediate neighboring sentence on each available side (`sentence`), or that
  same sentence-and-neighbor window rendered once with word-level change
  anchoring (`inline`), reporting omitted prefix/suffix lengths and 1-based
  column spans (`source_cols`, `output_cols`, `edit_source`, `edit_output`,
  and `word_source`, `word_output`, `anchors` in `inline` mode) while keeping
  full escaped text retained on `SafeDiff`, preserving identical terminal
  escaping via `escape_for_display`, keeping unchanged and abstained controls
  untouched (`no diff: the original was kept`), and falling back
  deterministically to the full line on unpaired hunks, short lines, ambiguous
  repeated-substring alignments, uncertain sentence/quote/bracket boundaries,
  or literal inline delimiter collisions (`fallback=marker_collision`).
  In `inline` mode, deletions (`[-...-]`) and insertions (`{+...+}`) always
  use non-color-only markers for plain, piped, `NO_COLOR`, and `TERM=dumb`
  output; optional terminal color (`--color auto|always`) is strictly additive
  around those markers and never relies on color alone. Offline four-arm
  comparison over 30 original unwrapped synthetic paragraphs in
  `fixtures/cli/diff-excerpt-30.json` (535 to 1,480 words, median 1,044 words;
  5 each across repeated phrases, shared names/pronouns, direct quotes,
  exceptions, NFD combining marks, and near-start/near-end edits; 24 display
  word-change pairs and 6 touch-up-accepted pairs) measures median displayed
  characters of 15,072 (`full`, 448,804 total), 699 (`fixed`, 20,116 total,
  21.56x reduction), 1,203 (`sentence`, 34,672 total, 12.53x reduction), and
  785 (`inline`, 22,839 total, 19.20x reduction) with zero lost edits, exact
  lossless segment reconstruction, and identical escaping. Against the
  synthetic marked explanatory context spans, both `sentence` and `inline`
  cover 30/30 without expansion (expansion-adjusted medians 1,203 and 785),
  whereas `fixed` covers 1/30 (counting full-line expansion when required
  context is omitted raises its median to 15,138, 446,929 total). Planted
  negative controls on 100+ word unwrapped paragraphs additionally verify
  start/middle/end single-word localization without line-level truncation,
  full-word anchoring across shared prefixes/suffixes and hyphenated words,
  single-occurrence localization among repeated identical words, single-word
  insertions and deletions with exception context, multi-edit localization,
  NFD combining-mark safety, literal marker-collision fallback, and hostile
  terminal control escaping under both plain and colored rendering. These
  deterministic offline checks do not change approval or rewriting and do not
  substitute for the two-human-reader label agreement and timed human review
  requested in #204.
- **Touch-up punctuation and identifier-case fidelity gate**: After literal token
  equality succeeds, `RewriteMode::Literal` enforces touch-up invariants rejecting
  six meaning-altering surface flips (`SentenceBoundaryChanged`, `MoodChanged`,
  `PolarityCommaChanged`, `RestrictiveCommaChanged`, `QuotationBoundaryChanged`, and
  `IdentifierCasingChanged`) with `semantic_mismatch` (printing content-free
  `meaning_invariant: <code>` lines in text reports, distinct from `semantic_uncertain`
  for word-token changes) while preserving legitimate punctuation and sentence-capitalization
  repairs. `rewrite-eval --meaning-check` exposes `literal_arm` over 12 curated Issue
  #194 cases, 14/14 legitimate touch-up controls with zero false abstentions, and 300
  seeded trials per flip class (300/300 rejected in each class, 0.99% exact one-sided
  95% confidence upper bound, `sufficient` status). The deterministic core suite
  (`core.json`) passes 74/74.
- **Security, DoS, and fidelity hardening**: Eliminates quadratic and unbounded paths
  in URL closer trimming (`trim_url_end`), ASCII letter run scanning in
  `emit_bullet_tautology`, `strip_leading_that`, `FindingCollector::overlaps_rule`
  (disjoint interval map), `RewriteEngine::assess_candidate` (capped at 16,384 ranking
  findings), `repeated_conclusions` (incremental 4-word window index and cap stop),
  `lint_fix_dry_run` (sweep-line overlap check and stale-span guard), and CLI/TUI
  `presentation::push_wrapped`; fixes repeated hyphenated `non-refundable` polarity
  counting, quote-group merge/split and inside-quote sentence-boundary checks in touch-up
  invariants, strict Myers alignment termination, symlink TOCTOU in
  `retonr model device-evidence` and `rewrite-eval --lint-controls` via retained
  direct/directory bounded readers, bidi/control metadata rejection in `lint_controls`,
  `CommandName::Lint` error envelopes and `-o -` stderr isolation in
  `retonr lint --fix-dry-run`, and YAML list-item `- uses:` pin enforcement in
  `scripts/check-repository.ps1`.
- **Comparative lint matching, proposed actions, and `--fix-dry-run`**:
  `EditorialComparison::compute_for_texts` matches findings across source and
  candidate by 24-byte context windows and adjacent word tokens so resolved earlier
  occurrences preserve accurate locations for later retained findings. `EditorialFinding`
  carries an optional `ProposedAction` across 16 deterministic rule families while
  structurally ambiguous findings remain `review`-only. `lint_fix_dry_run` and
  `retonr lint --fix-dry-run [-o PATH]` apply non-overlapping automated actions in
  bounded passes (up to 10 passes), verify fidelity (newline events, protected
  occurrences) and zero newly introduced findings after each edit, and write `-o PATH`
  only when `retonr check` accepts the resulting candidate.
- **Dash and pileup narrowing plus offline hash-only lint controls**
  ([#193](https://github.com/blisspixel/retonr/issues/193)):
  `excessive_dash_density` skips unspaced numeric en-dash ranges between ASCII digits
  (such as `1999-2003` written with U+2013), and `transition_pileup` /
  `summary_pileup` normalize firing against 1,000-word density (`rate_met(count,
  words, 3, 3)`) so sparse markers in long documents stay quiet. `rewrite-eval` adds
  zero-network `--lint-controls <MANIFEST> --controls-dir <DIR>` (enforcing
  `redistribution == "none"`, non-symlink traversal, SHA-256 verification on raw
  file and slice bytes, distinct measured slice digests even across different
  sample IDs and paths, optional data-policy provenance metadata including
  `cluster_id`, `period`, `source_title`, `canonical_url`, `retrieval_date`,
  `permitted_purpose`, `attribution`, `reviewer_decision`, and `slice_rule`, exact
  word-count matching, and content-free JSON rate reporting) and
  `--lint-writing-samples <LIBRARY>`. Reports cover all 47 `RuleCatalog::ALL`
  families (`all_families` alongside triggered `by_family`), per-register,
  per-period, per-language, and per-length-band strata, rates per 1,000 and per
  10,000 words with exact one-sided 95% Poisson lower/upper bounds, and document
  firing shares with Wilson 95% and exact one-sided 95% Clopper-Pearson binomial
  upper bounds, requiring `>= 100,000` words and `>= 30` distinct `cluster_id`s
  before reporting `"sufficient"`. Optional `--max-rate-per-10k <RATE>` evaluates
  every catalog family against a predeclared rate ceiling (reporting both observed
  `passed` and `strict_upper_bound_passed`), and `--compare-lint-controls
  <BASELINE_REPORT>` compares saved hash-only reports for per-family regressions
  and corpus comparability, exiting non-zero on breach or regression. Measuring
  `licensed_pre_ai_human_v1.json` reports 8 documents (8 distinct clusters across
  `1980s`, `1990s`, and `2000s`), 1,210 words, 0 findings across all 47 catalog
  rules, `0.00` per 1,000 and per 10,000 words, a 95% Poisson upper bound of
  `24.76` per 10,000 words, and a 95% exact binomial document-share upper bound of
  `31.23%` (`insufficient_evidence` until an owner-authorized held-out corpus is
  supplied locally).
- **Algorithm-agile provenance for retained runtime-source evidence**
  ([#200](https://github.com/blisspixel/retonr/issues/200)):
  `rewrite-ollama-package` now emits and verifies schema-versioned canonical
  `RetainedSourceProvenanceRecord` values (schema version 1) preserving exact
  immutable byte sizes, `sha256`/`sha384`/`sha512` digests, exact source editions,
  verified key fingerprints and schemes, preserved historical timestamps, signature
  suites (`openpgp_rsa_v4_historical`, `rsa_pkcs1_sha1_alpine_historical`,
  `ml_dsa_87_fips204_prospective`), and authority profiles
  (`historical_classical_retained_v1` vs `prospective_cnsa_2_0_pq_v1`). Historical
  Rust 1.97.1 and Alpine 3.23.3 upstream records remain explicitly labeled
  `historical_classical_retained_v1` / `historical_classical_accepted_not_pq`, are
  never relabeled as post-quantum, and fail closed with `AlgorithmDowngrade` when
  presented against `prospective_cnsa_2_0_pq_v1`. Offline verification rejects
  wrong source bytes, wrong `sha256`/`sha384`/`sha512` digests, wrong keys or
  fingerprints, malformed or truncated FIPS 204 ML-DSA-87 envelopes (enforcing
  exact 2,592-byte public keys and 4,627-byte signatures), missing or unknown
  suites/profiles, noncanonical JSON, and tampered timestamps. Prospective
  FIPS 204 ML-DSA-87 verification now runs natively offline in pure Rust via
  `fips204` (`0.5.2`, `ml-dsa-87` feature only, `fips_validation_claimed: false`)
  over the canonical provenance payload (`prospective_ml_dsa_87_signing_payload`
  with fixed context `ML_DSA_87_SIGNING_CONTEXT`), rejecting single-bit
  signature flips, payload/metadata tampering, wrong public keys, and zero-`rho`
  keys, and `verify_rfc10073_key_separation` /
  `verify_provenance_bundle_key_separation` enforce RFC 10073 section 9.3 key
  separation across classical and PQ suites and distinct roles (rejecting reused
  key IDs, fingerprints, raw key material, and shared 32-byte key / `rho`
  prefixes). Official upstream Rust (`static.rust-lang.org`) and Alpine
  (`alpinelinux.org`) release channels do not yet publish independently rooted
  FIPS 204 ML-DSA-87 signatures for these retained inputs, so #200 remains open
  for upstream PQ release signing adoption. Local-only runtime isolation and
  empty production approval roots remain unchanged.

Schema 20 adds `generation_activation_decisions` and the single-slot
`active_generation_bindings` table to `rewrite-model-store`, with atomic
activate and deactivate transactions, cold read-only cross-table loading
(`load_active_generation_binding_v1`), legacy v1 `ArtifactRole::Generation`
activation deauthorization (`LegacyGenerationActivationDeauthorized`),
invalidation-aware cold readback, and verified migration from schema 19. In
`rewrite-app`, `GenerationOperationAuthority` binds one single-operation live
managed generation capability to a cold-loaded schema-20 active binding with
strict pre-call and post-call runtime, model, policy, and invalidation
revalidation, failing closed when production approval roots are empty or host
isolation is unsupported. In `rewrite-eval`, `VerifiedGenerationActivation`
and `VerifiedGenerationActivationCompiler` activate or deactivate a
`VerifiedGenerationQualification` with live join revalidation and fail-closed
invalidation checks.

Deterministic qualification recovery and reconciliation closure are implemented
across `rewrite-model-store`, `rewrite-app`, `rewrite-eval`, and `retonr`:
read-only reconciliation inspection (`list_qualification_plan_reconciliation_v1`,
`inspect_qualification_plan_reconciliation_v1`,
`ArtifactRepository::inspect_qualification_reconciliation`, and
`CandidateGenerationEvidenceRepository::inspect_staging`) classifies stored
plans and `.staging` leftovers without mutating SQLite or disk; exclusive-lock
bounded forward-interruption closeout
(`ArtifactRepository::closeout_interrupted_qualification_plan` and
`rewrite_eval::recover_interrupted_qualification_plan`) atomically persists
exact schema-11 non-completed terminal receipts and companion
phase-interruption records for interrupted non-terminal plans while failing
closed on pristine, corrupt, storage-mismatched, and ambiguous-commit states,
remaining idempotent on repeat calls, and never fabricating passed attempts,
retrying model traffic, or creating qualification records; exclusive-lock
explicit staging cleanup (`clean_stale_staging` / `clean_qualification_staging`)
verifies strict containment inside `generation-evidence/.staging`, rejects
symlinks, hardlinks, path escapes, and active leases, and returns a structured
cleanup receipt; and `retonr doctor` and `retonr model pending-operations`
surface non-pristine plans, orphaned staging entries, and `qualification.*`
recovery actions strictly read-only in text and JSON output.

Deterministic zero-network protocol plan projection
(`project_stage_one_smoke_suite`, `project_stage_two_editorial_suite`,
`project_full_checked_in_editorial_suite`, and `project_suite_repetitions`)
maps the 8-case Stage 1 smoke suite (with fixed, reversed, and
deterministic-shuffle repetitions) and the checked-in synthetic editorial
corpora into immutable schema-9 cluster, case, contract, and suite records, and
is exposed offline via `rewrite-eval --project-smoke` and
`rewrite-eval --project-editorial` with bit-identity verification.
In `rewrite-engine`, deterministic meaning-invariant hard gates
(`check_meaning_invariants`, `meaning_invariants` gate, and
`ClaimComparisonSemanticEvaluator`) enforce negation/polarity, deontic
modality, structured/named identifier, number-unit/threshold direction, and
quoted-span preservation on non-literal candidate evaluation before any
semantic evaluator can approve a candidate. `rewrite-eval --meaning-check`
runs the pinned offline Issue #134 adversarial meaning-check suite across
UTF-8 messages covering four registers, comparing `no_op`,
`deterministic_linter`, `valid_candidate`, and planted adversarial meaning-flip
twins under both a naive surface-similarity decoy evaluator and
`ClaimComparisonSemanticEvaluator`, proving deterministic hard rejection and
bit-identical output across `--workers 1` and `--workers 4` with pinned offline
provenance and an explicit `INV-P06` assurance notice.

All six production approval roots and allowlists remain empty, no model and
runtime combination is qualified or approved for production live generation,
and Linux host-run qualification execution and human adjudication remain
pending.

Model-free CLI, engine, text-adapter, and TUI hardening and usability fixes
are implemented: `locate_invisible` runs in linear time with bounded run
memory and early exit; `links` uses a per-document line index and supports
trailing-slash `--path-prefix` values (including `/`), balanced nested
parentheses in URL extraction, UTF-8 BOM preservation, and `retonr links rules`
catalog discovery; `retonr lint --list-rules` lists all 47 rule families
offline; single-document and comparative `lint` enforce a 16,384-finding cap,
handle UTF-8 BOMs and lone-CR line breaks consistently, report all unquoted
occurrences of exact-phrase rules, and show retained findings in comparative
text output; `check` rejects candidate UTF-8 BOM injection on BOM-less sources,
rejects `--style-sample -` stdin collisions and `--format json -o - --diff`
stream collisions, fixes structure-failure reporting on length-changed lines,
and attaches colliding path diagnostics to existing-destination errors; parse
errors and diagnostics escape Unicode bidi and invisible controls; Windows
direct-read and in-place link checks open handles without following reparse
points; and `retonr tui` supports `-r`, shows `[wrap:on|off sync:on|off]`,
sorts findings with line/column locations and comparative tags, highlights
source and candidate spans on their own lines, auto-scrolls to located spans,
clamps pane scrolling, and guards/scrolls the help overlay.

Shared typed document selection, metadata intake, bounded catalogs, and an
asynchronous read-only review bridge are implemented in `rewrite-app`. Catalog
selection binds an exact portable path and expected digest to retained unaliased
reads. Incomplete sidecar lookup requires a decision, including when appending a
suffix exceeds the native filename limit. Catalog discovery preserves sorted
results, exact counterpart matching, typed skipped reasons, original cancellation,
and the existing entry, depth, file, and aggregate byte ceilings. CLI inspection
and discovery consume thin adapters. The review bridge coalesces pending work,
rejects stale operation IDs, preserves failed submissions, and confines joining
to a supervisor thread. Focused validation passes 58 Windows and 63 Linux document
tests, including 13 operation and 10 state regressions. Strict application lint
passes on both platforms, with strict Windows workspace lint and documentation.
These shared services prepare native presentation; no desktop window, accessibility
qualification, generation capability, or runtime admission is established.

CLI editorial lint now reports unreadable input diagnostics matching check, naming
the unreadable source or candidate path across single, comparative, and directory
inspections without leaking document content. Native Linux managed observation tests
bind replacement descriptors deterministically onto closed diagnostics numbers,
preventing parallel test descriptor allocation contention.

TUI catalog selection now consumes shared intake too, including digest revalidation
and decisions for sidecars added after discovery. A headless presentation state
owns its review bridge, tracks accepted input byte counts and explicit lifecycle
states, and rejects stale or duplicate completions. Cancellation remains a request
until its tagged outcome arrives; a permanently failed mailbox settles the review
as failed rather than leaving it loading indefinitely.

The Linux control transport now gives finished build messages their exact bounded
codec envelope, including the verified output-tree summary and both permitted
32 KiB stream captures. A regression reproduced rejection under the old generic
ceiling; the finished-only bound preserves every other message limit. Maximum,
oversized, truncated, and wrongly classified frames are exercised. The fresh real
build attempt failed during bootstrap completion after publishing its first root;
stream saturation is a plausible cause, not a retained observation. It did not
produce a runtime pair or qualify a runtime.

A subsequent immutable-source attempt failed before publishing bootstrap outputs.
A separate inert diagnostic observed the root-preparation checkpoint 37.090 seconds
beyond the original startup deadline. Bootstrap preparation had reused the
30-second startup deadline even though the parent already allowed a distinct
600-second preparation phase. The helper now uses one immutable preparation
deadline followed by one 30-second child handshake, preserving the existing parent
ready ceiling, whole-operation deadline, and original cancellation. Expired
startup controls retain the existing typed startup-timeout cause. The fix passes
167 isolation unit tests and all 12 required native tests, with strict lint,
formatting, and repository policy. Both real attempts and the diagnostic are
terminal, with retained evidence. A fresh exact-source runtime build and cold
readback remain the next checkpoint; no runtime or model tuple is admitted.

Failed resource qualification now closes through the consuming Active operation
into a negative Completed receipt and inert Rejected record, with human review
Skipped. One transaction reconstructs the complete existing canonical execution,
repeatability, and resource parents before inserting the terminal suffix. Exact
replay and cold readback verify canonical bytes and indexed fields. Original
deadline and cancellation precedence, same-subject joins, and independent
uncancelled finalizers remain enforced. Postcommit cancellation or finalizer
failure can return an error while leaving an inert Rejected record; these rows
grant no qualification, activation, selection, or generation authority. Focused
Windows and Linux rejection scenarios, full store suites, and strict evaluation
and store lint pass. Positive human adjudication and qualification remain pending.

The release notice collector now preserves exact bundled font license filenames
and AUTHORS materials while excluding font binaries and unrelated assets. Cached
font archive verification retains its legal texts verbatim. Native dependency
adoption still needs pinned upstream fallback materials when crate archives omit
required notices; no desktop dependencies have been added. Native adoption also
requires merging verified supplemental code licenses when an archive already
contains font notices. Retained candidate archive and upstream-material research
does not yet establish a resolved shipping dependency closure.

The integrated native-foundation batch passes 2,805 Windows and 3,033 Linux
workspace tests and doctests before its final state and transport follow-ups.
Focused follow-up validation covers the current document services, CLI adapters,
167 Linux isolation tests, and all 12 required native tests. Final cross-platform
CI, warnings-as-errors lint and documentation, legal notice checks, and the 80
percent Rust line coverage floor remain publication gates.

Successful generation attempt ledgers, Passed repetition results, and complete
repeatability phase manifests now publish through the existing schema 11 and 16
contracts. Publication retains the exact Active subject, original deadline,
ordered attempts, and independent finalizers. Phase transactions verify canonical
bytes and indexed fields for both receipt sets, the deterministic evaluation, and
all seven judge records. Persisted records remain inert. Local focused validation
passes 41 Active tests and two ledger tests, including corruption, cancellation,
replay, and finalization failures. Durable resource publication now follows this
closure. Approved resource evidence, positive human adjudication, and the final
generation qualification compiler remain unfinished.

Active now publishes exact ordered resource results and their derived Passed or
Failed phase manifest atomically through existing schemas 13 and 11. Publication
reconstructs the complete durable repeatability and execution parents in the same
transaction, checks exact subject and repetition order, and independently reads
back canonical records and indexed fields. The original deadline and cancellation
precedence, mandatory independent finalizers, immutable replay, and terminal
failure behavior remain enforced. Thirty-two focused resource tests pass,
including fourteen real Active and database scenarios, rollback, corruption,
missing parents, caller-status substitution, postcommit cancellation, and
finalization failure. Strict evaluation and store lint pass. Positive fixtures
remain private test code; production approval roots remain empty and persisted
records grant no live authority.

The integrated folder and repeatability batch passes 2,767 Windows workspace
tests and doctests, 2,974 Linux workspace tests and doctests, strict workspace
lint on both platforms, and a warnings-as-errors Windows documentation build.
Linux managed isolation is exercised with the static target fixture required by
the native launch contract. Repository policy, Markdown, workflow lint, dependency
checks, and legal-notice regressions also pass. Cross-platform CI, its native
gates, and the unchanged 80 percent line-coverage floor remain publication gates.

The integrated bootstrap, intake, and resource follow-up passes 2,771 Windows
workspace tests and doctests, 2,993 Linux workspace tests and doctests, strict
workspace lint on both platforms, and a warnings-as-errors Windows documentation
build. Windows signal cancellation uses a stdlib native event sender with atomic
target publication, preserving the original deadlines, exit 130, typed
cancellation, and zero registered artifacts. Cross-platform CI and its coverage
and native gates still must pass for the final published revision.

The experimental read-only terminal workbench is available through `retonr tui
SOURCE`, with an optional `--candidate FILE` and repeated `--protect TERM`. It
uses the same application validation and editorial lint as the CLI. A bounded
worker supports reload, cancellation, and stale-result rejection; safe previews
escape terminal controls. Interactive mode requires terminal input and output.
`--plain` supports bounded text or JSON output for accessible terminals and pipes.
Complete UTF-8 regular files up to 16 MiB each are validated before previews are
clipped. The workbench does not generate or write documents. Its status
line leads with the same verdict word as a text check. When the record locates
a span, the line and column follow, and that source line is shown in reverse
video in both the source and candidate panes. Pane text wraps at the pane
width. Source and candidate scrolling stays locked until `s` unlocks it.
Escape closes help, then quits. Borders use the terminal foreground, dim or
bold, so a theme that maps bright black to the background still shows them.
Full profiles, generation workflows, and the native desktop application remain
pending.

The workbench also supports explicit `--recursive` folder review, with exact
relative-path candidate pairing and `--document` selection. Bracket keys navigate
while idle; reload rediscovers and retains the exact selected relative path.
Discovery remains bounded to 4,096 entries, depth 8, and 64 MiB per root. Only the
selected supported UTF-8 document is reviewed. Missing or unsupported candidates
remain source-only with explicit disclosure that checks did not occur. Selected
bytes are reacquired through retained-root reads and matched to discovery digests.
Linux process evidence covers real terminal navigation, changed-file reload,
normal quit, Ctrl+C exit 130, terminal restoration, and unchanged documents.

`DocumentReviewService` now owns complete-input inventory, candidate checking,
editorial comparison, original cancellation, and bounded previews in the shared
application core. Retained filesystem reads now also live in the shared core;
typed metadata decisions now also live in the application core; labels and safe
rendering remain presentation responsibilities.
The service neither generates nor
writes. Finding ceilings are enforced during matching; successful bounded results
match the complete lint kernel and excessive results return errors rather than
partial evidence. Marker occurrence ordinals are derived in one scan per marker,
preserving quoted occurrence counts and saturated ordinals without quadratic
rescanning. Phrase and window ordinals keep the same exact-evidence count in one
forward pass, and a full finding cap stops later phrase emission. Eight focused application review regressions and ten engine lint
regressions pass locally, with strict application and engine lint checks. This
shared headless foundation prepares desktop integration but does not establish a
native application, accessibility, or generation qualification.

The shared `document_input` module preserves coherent bounded regular-file reads,
explicit link and alias policies, retained parent identities, and the private
concurrent-change error marker. CLI and TUI use thin adapters, retaining stdin and
command error envelopes. Six Windows reader regressions, 131 CLI unit tests, and
strict application and CLI lint pass. Linux verification passes all nine reader
regressions, including races and FIFO replacement, all 134 CLI unit tests, and
strict application and CLI lint. Single-file sidecar detection now appends suffixes
to native path bytes before display conversion, covering non-UTF-8 Unix filenames
without silently skipping an adjacent `.c2pa` or `.xmp` file.

The fresh retained candidate frozen at `70d5cf3` independently verifies all 38
input members and reaches the real private bootstrap through signed package and
Rust component installation. Its first public verifier attempt terminates with
`BootstrapRootPreparation`, without independent-pair authority. A retained syscall
trace and privileged reproduction identify a mount-order defect: a nonrecursive
root self-bind performed after child mounts hides the writable Cargo and output
mounts, and Cargo configuration creation fails with `EROFS`. Previous candidates,
the exact failure logs, and the original operation deadline remain preserved.

The private root self-bind now precedes child mounts, with the root sealed
read-only last. A real privileged, network-free regression reproduces the previous
hidden mounts and `EROFS`, then verifies read-only root and input flags, unchanged
write refusals, the exact writable output alias, writable Cargo and target tmpfs,
Cargo configuration creation, and the null-device boundary. All 141 ordinary
isolation unit tests and strict Linux isolation lint pass. The regression is
mandatory in both native CI and instrumented coverage; the 80 percent floor is
unchanged. A fresh independent bootstrap pair is still required from the fix's
committed revision.

The fresh `60fd7b0` candidate rechecks all 38 inputs and passes private root
preparation, then terminates with `BootstrapRootVerification`. Static review
identifies the next missing seam: bootstrap launches the ordinary runtime builder
instead of executing the retained recipe's four Rust program builds.

Bootstrap now requires the exact canonical recipe and executes its four fixed
Cargo commands through the retained signed toolchain. Runtime-build arguments
and ambient capability variables are excluded. Bounded diagnostics retain the
first build failure, and only the four exact regular executable outputs are
copied before the existing static and archive checks. A retained signed linker
canary identifies Rust's required musl loader and libgcc payloads. Sandbox grants
cover only those exact validated read-only files, with execution limited to the
loader. The privileged library regression checks aliases, writable and stale
mount handles, unlisted files, host reads, and payload writes; it is mandatory in
native and instrumented CI. Instrumented parent and child profiles independently
merge successfully. All 154 ordinary isolation tests, strict Linux isolation lint,
and all 12 required-native integration tests pass. A fresh committed-source
independent pair is still required; no admission is established.

The retained `2fefa3c` candidate revalidates all 38 input members and completes
primary compilation inside the private sandbox. Publication then refuses Cargo's
internal release artifact hardlinks. The namespace child exits, but a retained
command-owned control endpoint prevents the guardian from observing channel EOF.
This attempt does not establish an independent pair or an executable closure.
The owned experiment is host-terminated after the namespace child exits; this is
not a typed public cancellation outcome. Its original deadline and diagnostic
log are retained, and both output roots remain empty. The follow-up verifies the
exact internal Cargo alias, materializes single-link published files, and releases
inherited command endpoints immediately after spawn in bootstrap, controlled
build, and managed launch. Final output verification and a fresh independent pair
remain required. All 160 ordinary isolation tests, strict Linux isolation lint,
and all 12 required-native tests with a rebuilt helper pass. Regressions cover
child-exit and spawn-failure EOF, exact Cargo alias
materialization, and refusal of foreign aliases, extra links, symlinks, and
replacement. Independent review finds no further actionable defects in these
changes.

The fresh `ad6e52d` candidate completes the first bootstrap's four program
comparisons and three archive regenerations, and its namespace child exits
successfully. The public caller then terminates with
`Execution(Isolation(ControlledBuildObjectMismatch))`, before host output
publication. The guardian's directory collector still opens
`/proc/self/fd/NUMBER`, although its private root intentionally has an empty
`/proc`; only the child's separate mount namespace remounts proc. Both host output
roots remain empty, the original deadline is retained, and no independent-pair
authority is established. The follow-up enumerates held directory descriptors
directly while preserving anchored opens and exact output validation. Its actual
privileged no-proc regression passes in a networkless container: the old lookup
fails with `ENOENT`, while repeated collection, empty-root checks, publication,
exact readback, mode preservation, and alias refusal succeed. All 160 ordinary
isolation tests and strict isolation lint pass. The no-proc regression is required
in both native CI and instrumented coverage. Its instrumented parent and child
profiles merge successfully without write errors, and all 12 required-native
tests pass with a rebuilt helper. Production filesystem grants remain unchanged.

The fresh candidate frozen at `61fc8f19aa7d7d9ecb7c90e048c84f5990148a39`
successfully executes both independent private bootstrap roots. Each publishes
all four exact retained programs, and the public verifier's establishment and
live revalidation both pass. The exact 38-member input set is
`41e403bc7bab7ce63e784afcd7dcbdd44a2cb204cc663cfcc73dc2b1b1d1ffea`;
the authenticated retained-program closure digest is
`e55ab5b21352277f85d350ea5aa7b2358881511ae0f69ecdf70633fb406bb2f2`.
The original absolute deadline and networkless execution limits are preserved.
The live lease ends with its caller process; retained logs cannot recreate it.
This evidence binds that frozen revision, rather than subsequent documentation
commits. All 371 legal subjects remain pending review, production approval roots
remain empty, and no runtime or model tuple is admitted. The corrected source
passes all 14 hosted CI checks with 83.61 percent Rust line coverage. The
integrated Linux workspace passes 2,999 tests and doctests plus strict lint.

Native channel acquisition now refuses a Linux TCP self-connection whose local
and peer endpoints are identical. A real kernel regression demonstrates a socket
receiving its own bytes without a listening target. Distinct exact-endpoint
connections remain accepted, and retries retain the original deadline. All three
focused regressions, strict Linux isolation lint, and all 12 required-native
managed integration tests pass; the latter include the unchanged non-listener
deadline assertion that exposed this defect in instrumented CI.

An application-owned all-pass runtime admission review compiler now composes
three independently reverified static controls with cleanup-gated execution
records and three opaque live controls. It derives all six statuses, checks the
exact source and foundation bindings, performs final fresh validation, and
independently reads back its canonical schema-2 review. This is inert material;
production admission, license, cloud-disable, and worker policy roots remain
empty. Local verification includes 2,737 passing Windows workspace tests and
doctests, 2,672 passing Linux instrumented workspace tests, 133 passing isolation
unit tests, strict workspace lint, a native Linux terminal smoke, and 81.25 percent
overall Rust line coverage in the integrated batch. A terminal cleanup follow-up
serializes rendering with panic restoration; its 34 focused regressions pass and
combined local coverage remains 81.22 percent. CI validates root-level raw profiles
before reporting coverage, retaining corrupt bytes and diagnostics while rejecting
tool errors, requiring native profiles, and preserving the 80 percent floor. The
three actual pinned Rust installer archives also pass the production bounded
extractor and component installer after fixing their
metadata collision. These checks do not establish cross-platform terminal or
production runtime qualification. See the
[terminal workbench and admission review plan](planning/0.2-terminal-workbench-and-admission-review.md).

The private Linux bootstrap now regenerates canonical archives from retained,
kernel-verified read-only roots using numeric snapshots and one file at a time.
The public mutable-input normalizer retains its held-file contract. The frozen
4,096 descriptor ceiling is unchanged. Native regressions pass for 8,193 files,
mutation and unsafe-input refusals, long-path normalization, and exact retained
source, vendor, and crate archive equality, including the 19,781-file vendor tree.
Archive corruption and output-identity replacement are rejected. The updated
isolation library passes 138 instrumented unit tests, strict Linux lint, and the
mandatory native fixture; combined local line coverage is 80.95 percent. These
results fix a real reconstruction blocker, but do not establish the independently
authenticated bootstrap pair, runtime build pair, semantic review, or admission.

The next real retained candidate exposed two preparation defects: Cargo's vendor
export omitted authenticated Git metadata files, and its checksum JSON included
an advisory field outside the closed schema. The corrected candidate reconstructs
lossless payloads and exact `files`/`package` checksum records from all 319
authenticated raw crate archives. Strong upstream, Cargo, and license byte
closures then pass before private bootstrap. A separate preparation fix preserves
the authenticated BusyBox executable role before acquiring its lease.

Actual private execution exposed APK's temporary-root persistence refusal when
installing the retained libgcc package offline on tmpfs. The installer now uses
only `--force-non-repository` alongside its existing no-cache and no-network
options; signature checks remain enabled. A 30.41-second privileged networkless
regression uses the exact pinned Alpine rootfs, BusyBox, and signed package,
reproduces the original exit 99, accepts the genuine package through the production
installer, and rejects a signature mutation in a valid recompressed archive.
Three ordinary installer regressions and strict Linux isolation lint also pass.
The upstream behavior is documented in [apk-tools 3.0.3](https://raw.githubusercontent.com/alpinelinux/apk-tools/v3.0.3/src/app_add.c).
This fixes a concrete execution blocker; the authenticated bootstrap pair must
still be earned from a new committed source revision. Runtime build, admission,
and model qualification remain pending.

| Component | Current behavior |
| --- | --- |
| `rewrite-types` | Versioned document, candidate, gate, status, reason, edit, rewrite-record v2, redacted generation provenance schema 2 whose marking assurance stays `unresolved`, content-redacted typed claim-evidence contracts, and an inert extractor manifest |
| `rewrite-text-adapter` | Bounded UTF-8 parsing, optional BOM retention, newline fingerprints, exact no-edit output, apply, reparse, verification, and a content-redacted pre-model inventory of encoding, controls, and possible unstructured-text Content Credential wrappers |
| `rewrite-engine` | Cancellation, typed value protection, sentinel integrity, hard gates including deterministic non-literal meaning-preservation invariants (`negation_changed`, `modality_changed`, `identifier_changed`, `quantity_unit_changed`, `quoted_span_changed`), closed structure and semantic evidence boundaries, deterministic claim comparison (`ClaimEvidenceComparator` and `ClaimComparisonSemanticEvaluator`), an informational shadow claim-comparison gate with no eligibility authority, reason priority, lexicographic selection, and document-atomic abstention |
| `rewrite-model` | Separate immutable single-file and canonical artifact-set identities; strict package-source and transformation evidence; complete runtime-package and model-package manifests with distinct entrypoint, generation-worker, forbidden-utility, helper, dependency, resource, configuration, license, provenance, and transformation roles; inert native-load observations; typed runtime-build and effective-state derivation from package and load evidence; additive effective-package v2 member uses with shared-byte purpose-union validation; strict bounded inert generation-qualification cluster, case, suite, repetition, stable generation-system, planned-attempt, qualification-plan, prelaunch precursor, managed-evidence, cleanup, bundle, readback, receipt, completed-or-failed attempt, pre-output selection-policy, repetition-scoped receipt-set, ordered receipt-pair, deterministic report-relationship, and portable deterministic-evaluation records with exact manifest, ordinal, source, request, output-ceiling, runtime, model, effective-state, effective-package, candidate, semantic-suite-order, report-summary, and status relationship validation; frozen qualification v1 authority; and a distinct inert claim-extraction qualification v2 record and ID that cannot enter v1 activation |
| `rewrite-model-store` | Durable SQLite schema 20 preserving every schema 1 through 19 artifact, lifecycle, activation, package, evidence, preregistration, generation-system, portable plan, case, and terminal-evidence contract; atomic generation-qualification policy and complete-projection preregistration with typed canonical readback; atomic effective-package V2 and generation-system foundation persistence; atomic portable plan persistence with bounded recursive cold readback; exact pretraffic candidate precursor checkpoint; atomic completed-or-failed candidate execution closure over managed evidence, cleanup, bundle, root-bound storage reference, bounded readback, receipt, and attempt records; additive schema 11 terminal-evidence tables for platform evidence, license evidence, attempt-ledger manifests, candidate-generation-failure repeatability results, repeatability, resource, and human manifests, operation receipts, and phase interruptions, with an atomic cohort writer and no live authority; additive schema 12 judge-execution tables for candidate judge plans, schedules, request aggregates, response aggregates, observation batches, managed local judge receipts, and candidate judge joins, with an immediate-transaction cohort writer and no qualification, activation, or live-use authority; additive schema 13 phase-evidence tables for resource-attempt results, resource-policy denials, and human-adjudication-policy denials, with separate immediate-transaction writers for one phase-policy denial and one resource-attempt result, and no qualification, activation, or live-use authority; additive schema 14 candidate-generation receipt-set table with one immediate writer and no qualification, activation, or live-use authority; additive schema 15 candidate-deterministic-evaluation table with one immediate writer and no qualification, activation, or live-use authority; additive schema 16 repeatability terminal-result table with one immediate writer and no qualification, activation, or live-use authority; additive schema 17 generation-qualification record table with one immediate writer and no qualification, activation, or live-use authority; additive schema 18 generation-qualification invalidation table with one immediate writer and no qualification, activation, or live-use authority; additive schema 19 generation-qualification selection table with one immediate writer and no qualification, activation, or live-use authority; additive schema 20 generation-activation decision and single-slot active generation binding tables with cold read-only cross-table verification and invalidation checking; legacy v1 generation activation deauthorization rejecting `ArtifactRole::Generation` writes while preserving historical readability and non-generation roles; exact supported-schema inspection; single-epoch exact-handle backup and atomic migration from schemas 1 through 19; recursive relationship checks; immutable-conflict detection; fail-closed recovery; and bounded coherent artifact-state inventory |
| `rewrite-inference` | Backend-neutral bounded discovery, adapter-admitted output-contract digests, candidate generation, a distinct claim-output contract, structured completion, and a provider-neutral local-judge attempt contract with exact choices, sorted rubric clauses, and bounded cited byte spans; content-redacted debug and error surfaces, cancellation, deadlines, and deterministic fakes |
| `rewrite-grounded` | Structured masked prompt envelope, exact inference policy, proposal-only candidates, and redacted generation provenance |
| `rewrite-ollama` | IP-literal loopback-only native API adapter with bounded bodies, explicit parameters, exact candidate-contract discovery, candidate and structured completion, terminal-stop enforcement, concurrency, cancellation, pre-call and post-call identity checks, coherent read-only runtime, inventory, model-description, and residency preflight; a caller-supplied retained HTTP/1 session with one preflight, an absolute 4 MiB UTF-8 completion-input ceiling enforced before wire serialization or completion traffic, structured completions, connection callbacks, monotonically ordered response checkpoints, nonserializable content-free request and response receipts, and an opt-in v0.32.15 nine-response completion profile that binds two equal post-generation runtime-reported residency observations while proving neither handler, model use, resident-page identity, effective identity, nor qualification; a separate caller-stream runtime-only probe limited to one 1 KiB-capped `GET /api/version`, exact typed version equality, and non-authoritative version evidence; no connector, pool, retry, reconnect, or fallback path; inert exact-version cloud-disable declaration and startup-marker evidence whose production reviewed-runtime allowlist is empty; and a separate exact version, package, and backend-conditional worker generation policy whose production allowlist is also empty |
| `rewrite-ollama-package` | Strict bounded parsing of the accepted Ollama manifest-v2 layer shape and GGUF v3 metadata and tensor table, followed by deterministic reconstruction of one canonical six-member model artifact set and semantic model-package manifest; inert full LocalArchive foundation verification that re-derives source, descriptor, logical-binding, artifact-set, model-package, provenance, and logical license-member relationships from exact streams, plus a narrower binding recheck that is valid only after an independent complete member rehash; bounded reconstruction of one reviewed Linux x86_64 GNU libc Ollama runtime package from a layout and exact member bytes, including exactly one generation worker, an isolation helper that must not be code-loaded, and an exact transformation record whenever the package differs from its source artifact set; the unchanged schema-1 exact package-review disposition; a typed canonical controlled-build input manifest that requires the source, module, checksum, toolchain, compiler, assembler, linker, build-script, native-package, standard-library, helper, and license closure plus an explicit offline CPU-only policy, cleared environment, and ordered arguments, independently hashes every component stream, and derives a content-free build plan; a typed two-attempt build report compiler and verifier that hash layout, SBOM, provenance, transformation, isolation, and bounded stream evidence, reconstruct both runtime trees, and independently derive byte-identical or different output disposition; and additive schema-2 controlled-source-build compilation and verification that accept only paths, evidence classes, and control results, hash every bounded evidence record, consume the verified input closure, reconstruct the runtime even when the result is blocked, derive identity fields from bytes, and reject incomplete or inconsistent dispositions. These contracts have no admitted production record or policy authority; LocalArchive verification makes no upstream-authenticity claim, and the crate performs no network, qualification, activation, load, or execution |
| `rewrite-runtime-isolation` | Linux managed prelaunch isolation with an expected-identity helper copied into an executable sealed anonymous file before the first probe; fresh user, network, PID, and private mount namespaces; recursively private propagation; loopback-only networking; a private `/dev` exposing exactly one retained usable `/dev/null`; fresh PID-namespace procfs; ambient descriptor close-on-exec sealing with verified stage-two closure before target launch; and no-new-privileges plus complete capability reduction. The target-inherited seccomp policy permits only `AF_INET` and `AF_INET6` through `socket()`, denies every other socket family, denies `io_uring_setup`, namespace and mount escape APIs, device creation, `bpf`, `clone3`, and namespace-bearing `clone` flags, and requires seccomp mode 2 during target reobservation. The retained lease binds strict READY2 device evidence, mount and namespace identities, bounded mount-info parsing, usable null-device identity, exact device entries, private proc identity, retained-handle target launch, bounded startup streams, one namespace-local loopback and socket-diagnostics capability, repeated reobservation, and process-tree teardown. This is bounded device visibility evidence, not formal CPU-placement proof. A distinct retained controlled-build launch uses fresh user, network, PID, and private mount namespaces, recursively private propagation, and a fresh 16 GiB, 262,144-inode tmpfs at `/tmp`. The byte quota reserves 4 GiB of bounded scratch beyond the 4 GiB private-input and 8 GiB committed-output ceilings. Capability ABI 2 transfers exact path, byte-count, SHA-256, and retained-file declarations, copies at most 4 GiB into a normalized private input tree, verifies every copy, and remounts the complete tree read-only without exposing the caller input root. It exposes a distinct empty private tmpfs directory as the fixed output alias; the target never receives or mounts the retained host output. The parent independently observes the mount namespace. The helper revalidates the retained program, mapped input files, private aliases, and host output; the builder separately revalidates the capability ABI, input and private-output descriptor-to-alias identities, and output working directory. Landlock ABI 3 permits input reads and execution, exact read and write access to `/dev/null`, and writes only to the private output while denying ambient host reads and other device files. Stage two completes only after the coordinator is reaped and descendant-held diagnostic streams drain. The guardian then commits at most 4,096 output entries and 8 GiB of regular-file bytes, exports from retained private-file handles into the initially empty retained host output, rehashes during copy, and requires an exact host-tree recommitment. Cleared environment, bounded diagnostic tails and outer streams, bounded wall time, cancellation, and process-tree teardown remain enforced; deterministic unsupported results on Windows and macOS |
| `rewrite-runtime-source-builder` | Static offline coordinator for the reviewed Ollama v0.32.15 Linux CPU source build. Under capability ABI 2 it revalidates the inherited input and private-output descriptors against their fixed aliases and requires the private output as its working directory; extracts only the exact frozen archives; applies the retained transformations; invokes the frozen toolchain; assembles the bounded runtime tree; and writes layout, SBOM, provenance, and transformation evidence. Two developer-only preparation binaries normalize already-fetched local source trees and compile the frozen component manifest and review evidence. They do not fetch inputs or grant admission, qualification, activation, generation, or user-facing `retonr` CLI authority |
| `rewrite-runtime-attestor` | Safe bounded facade over native attached-listener and exact established-connection evidence: Windows owner-PID tables plus retained process and executable handles; Linux bounded `NETLINK_SOCK_DIAG` dump and exact retained-cookie queries plus a proc-root-relative holder scan anchored by pidfds, strict bounded effective-UID status parsing, relative descriptor inspection, namespace evidence, and a retained executable object; a Linux managed observer that consumes exact launch facts and a namespace-local diagnostics capability; Linux object-bound native-load observation; a distinct retained generation-worker observer that binds the exact descendant, parent chain, namespaces, zero-capability privilege state, reviewed v0.32.15 CPU command, static native closure, and byte-identical private GGUF mapping through final reobservation; a distinct canonical `authority: none` external-component discovery report that cannot be passed as an allowlist; a frozen-set verifier that binds exact discovery and separate review-evidence bytes before exposing expected components; deterministic unsupported results for exact native-load binding on Windows and for attached, managed, discovery, native-load, and worker observation on macOS; redacted inert evidence only |
| `rewrite-app` | Model-free candidate check; provisional grounded path; exact offline single-file and artifact-set lifecycle; schema-8 migration; whole-tree runtime and model package leases; retained handles for every runtime code member, including the worker, and every model-package member; bounded, cancellable, cursor-independent revalidation of exact retained model objects; static package attestation; and an opaque lease-bound managed Ollama input plan. The plan requires the exact six-member package, source, format, descriptors, roles, and explicit model reference; reconstructs the original manifest and content-addressed blob aliases without reopening host paths; retains the unique model-weight object for later worker observation; and exposes only redacted mapping evidence and the target-visible model identity. The closed v0.32.15 Linux composition requires a noncloneable verified launch capability that consumes the exact input plan and an independently approved LocalGeneration model-license authority bound to the same specialized lease. The production license approval policy is empty. Structural authorization performs no model rehash; launch revalidates immediately before private input materialization, fixes `ollama serve`, loopback, the cleared offline environment, and CPU-only visibility, and retains exact private runtime, launch, model, and license subjects without exposing raw handles. Cleanup uses an independent cancellation token and preserves combined isolation and authority failures. Exact private GGUF mapping supports bounded model-load evidence, not model use. The app-owned effective-package v2 path derives exact model, runtime, license, embedded-component, shared-byte purpose-union, exclusion, and isolation relationships only from retained capabilities. It releases typed evidence only after managed cleanup plus independent final model and runtime package revalidation, and rejects equal portable facts from a different live subject. The crate also provides inert installed-Ollama model reconstruction, managed import, package persistence, and readback; inert reviewed Linux Ollama runtime-package reconstruction, managed import, schema-6 package tables preserved unchanged by schema 8, and readback, with extra tree files failing closed and no cloud-disable allowlist change; a read-only controlled-build bundle verifier that validates ceilings before source access, pins a separate manifest and exact component tree, rejects indirect, multiply linked, missing, extra, changed, or digest-drifting input, retains the verified handles, and exposes a content-free deterministic build plan; a Linux-only executor that rejects source or attempt-root overlap, runs two fresh retained controlled builds, requires successful nontruncated results, independently rehashes each guardian-exported host tree, requires exact equality with the helper tree commitment, and retains member handles, fingerprints, and byte digests before return. That evidence seal detects substitution and later drift but is not an operating-system write lock. The executor revalidates every boundary, rejects unexpected or aliased output entries, derives app-owned isolation and stream evidence, and compiles a canonical independently verifiable two-attempt report; a durable evidence publisher that copies the complete frozen input set, both output trees, managed evidence, and report into one bounded application-owned tree, derives an exact content manifest, verifies and synchronizes staging, publishes without replacement, and supports independent retained reacquisition and full rehash; a build-stage review compiler that uses only that retained root, independently verifies its canonical schema-2 bytes, keeps all six semantic controls unrun, and grants no partial approval; and a non-authoritative two-operation runtime-admission runner. Discovery launches only the retained entrypoint, reparses canonical native discovery, and always cleans up with a fresh cancellation token. Final verification consumes the separately verified frozen native set, repeats exact managed process and package binding, performs the retained version probe and final reobservation, independently re-derives canonical native-load and managed-final records, and returns opaque foundation-bound native-closure, managed-startup, and cloud-disable passed controls. Neither operation mutates policy or grants admission. A separate managed-judge precursor closes the portable plan, schedule, request aggregate, judge system, runtime, model, static interpretation, characterized package, exact prepared isolation, and 14 policy bindings before releasing a noncloneable runner handoff. Its phase observer enforces the exact seven-response preflight and nine-response attempt profile, observes and reobserves server and worker state, and seals each request, response, complete residency receipt, contiguous ordinal span, and effective-state subject before schedule advancement. Its schedule-wide authority consumes the completed sequence, revalidates every attempt and ordinal span, and derives exact residency, process, native-load, connection, and effective-state aggregates plus a dedicated effective-state join. A distinct schedule-wide effective-package plan rejects a singular final-attempt surrogate, validates the exact prepared-isolation subject and every real retained attempt state, derives fresh V2 evidence from the common state, and releases the full authority only after cleanup plus independent model, runtime, evidence, and authority revalidation. The single-entry managed schedule executor applies one absolute deadline, executes every exact attempt, preserves cleanup and final-validation failures, derives a durable receipt with resident response ordinals `8..(7 + 9 * N)`, compiles canonical compatibility triage, and returns a nonforgeable opaque join with mandatory fresh full-record revalidation. An older inert managed-process attestor with caller-supplied loaded-component evidence, a cancellable pair-extraction service, and an informational shadow join retain their prior semantics. The controlled-build tools include developer-only binaries and an example runner, but no user-facing `retonr` command or admitted production runtime |
| `retonr` | Provisional `check` command with file or multiline standard-input documents, an explicit non-replacing output policy, opt-in `--in-place` (`-i`) with an implied sibling backup for a regular file, escaped interactive terminal rendering, a terminal raw-output double opt-in, escaped `--diff` (with opt-in display-only `--diff-context` modes `full`, `fixed`, `sentence`, and `inline`), `--dry-run`, and redacted `--trace`; a pre-model `inspect` command that inventories one file or directory: encoding, BOM, newline kind, control-class counts, sibling sidecar presence, and skipped child reasons, without stripping bytes, following links, or validating a Content Credential; `--recursive` is a bounded walk that skips hidden names, `target`, and `node_modules`; a `rewrite` command that validates one source, inspects `--data-dir` for a schema-20 active generation binding and an exact `--artifact-id`, distinguishes missing, inactive legacy v1, invalidated, corrupt, unsupported-platform, and unreviewed-runtime-policy states, and fails closed until a reviewed production runtime policy and live `GenerationOperationAuthority` exist; dedicated `version` and read-only `doctor` recovery commands that name migrate, removal-recovery, or `qualification.*` reconciliation follow-up without mutation, surface non-pristine qualification plans, orphaned `.staging` entries, and schema-20 active generation binding and invalidation status while explicitly marking legacy v1 generation rows as inactive and deauthorized, and report `marking_assurance` as `unresolved` on every report; generated `completions` scripts and a section-1 `man` page from the live CLI definition; plus an explicit-root offline model-artifact CLI for single-file import, exact artifact-set folder import, read-only `list` of registered single-file installations, read-only `inspect` of one registered artifact's declared facts, inventory, set inventory, read-only pending-operation inspection (including qualification plan reconciliation and `.staging` status), confirmed repository migration, selected reconciliation, selected set reconciliation, inactive removal, exact removal recovery, inactive set removal, exact set-removal recovery, and optional read-only `device-evidence` (`fitr`) of `fitr.retonr.evidence.v1` without qualification or a repository |
| `rewrite-eval` | A 74-case versioned positive and hard-negative suite with exact expectation results and transformation coverage, offline zero-network `--project-smoke` and `--project-editorial` protocol projection commands with bit-identity verification, an offline pinned Issue #134 `--meaning-check` adversarial suite comparing `no_op`, `deterministic_linter`, `valid_candidate`, and planted meaning-flip twins under naive surface-similarity decoy vs real hard fidelity gates with bit-identical `--workers 1` and `--workers 4` output, bounded qualification recovery orchestration (`recover_interrupted_qualification_plan` and `clean_qualification_staging`), four baseline contracts with an offline no-rewrite CLI and recovered fake-conformance attach for generative kinds, 120 cases across five balanced synthetic editorial groups, a writing-sample library, a research-only watermark-refusal corpus, an independent claim-shadow calibration runner, a strict exact generation deterministic-case contract that binds source identity and every predeclared expectation, retained exact generation case material, a versioned hybrid scorecard library and CLI that bind and execute exact deterministic suite pairs before normalizing blinded order-swapped triage observations, a typed retained-session local-judge executor that runs both orders after hard gates and returns a separate limited transport receipt, a version-gated v0.32.15 static installed-package-to-inventory binding that consumes an opaque nonserializable exact-runner receipt, a versioned non-generative Ollama observe or verify preflight, a separate native attached-process preflight that remains response-unbound, a retained-connection preflight with repeated native attribution, a Linux-only managed preflight library that binds retained runtime-package, isolation, process, connection, provider-declaration, read-only API, and native-load evidence and can additionally return an inert package-declared typed `RuntimeBuildIdentity`, and a one-shot managed generation bracket that independently requires reviewed cloud-disable status and an exact package-and-worker generation-path review; both production allowlists are empty and block the bracket before launch, the scorecard remains caller-declared and triage-only, model artifact and inventory identities remain distinct, the managed candidate-attempt executor returns either nonforgeable completed authority or an exact portable failed record while retaining its typed primary cause and every cleanup or revalidation cause behind redacted debug output, the completed receipt join produces a noncloneable and nonserializable verified candidate batch, the semantic-order batch-set join rederives its portable receipt set internally, the qualified deterministic compiler derives the portable hard-gate record from live batch-set and case-material authority with mandatory final revalidation, and the offline candidate-to-judge preparation join derives and retains the exact judge plan, two-order schedule, request aggregate, selected authorities, and compatibility hard-gate projection without runtime or network inputs. Its no-launch pairing boundary consumes and revalidates both real runner handoffs, requires complete plan, schedule, request-aggregate, and judge-system equality, and privately retains the paired authority. The consuming Active operation is the sole public high-level managed judge entry. It consumes exact preregistered repetitions in order, validates the complete operation scope, and supplies the retained Prepared deadline and one lifecycle to the crate-private executor. That executor consumes the paired authority once, runs the complete schedule, derives a cleanup-gated eval-owned durable receipt with the exact ordinal span `8..(7 + 9 * N)`, compiles canonical content-free compatibility triage, and returns a noncloneable, nonserializable opaque join. Public revalidation reruns exact triage from current candidate authorities and observations, rebuilds the complete join record, and requires full equality inside mandatory initial and fresh terminal authority validation. The chain has no CLI, its records remain inert, and its judge evidence remains probabilistic, triage-only, and unqualified |
| Fuzz targets | Protection round trips and plain-text no-edit byte identity |

Controlled-build seccomp denies `socket()`, `io_uring_setup`, pathname and stream
local socket pairs, and every `socketpair()` tuple except the
exact anonymous `AF_UNIX`, `SOCK_SEQPACKET | SOCK_CLOEXEC`, protocol-zero channel
required by the pinned Rust process launcher. An active canary verifies the exact
exception and the surrounding denials.

Managed judge response portability no longer depends on provider response-ID
uniqueness. Each `CandidateJudgeResponseV1` identity binds the exact plan, schedule,
zero-based schedule index, request identity at that position, and nested Ollama
transport response identity. Construction and decoding rederive the first four
associations from the separately loaded plan, schedule, and request aggregate.
Observation normalization, the response and observation aggregates, the managed
receipt relationship, and the portable join use that same schedule-indexed identity.
Repeated equal provider response IDs therefore remain valid nested evidence while
the two presentation records remain distinct. The underlying Ollama response ID
also binds the complete structured request, including its presentation-specific
seed, so equal candidate and output bytes do not normally produce equal provider IDs
in a valid admitted request aggregate. Neither identity is execution, model-use,
semantic, or qualification proof.

The model layer also contains the implemented strict bounded phase-evidence
contracts: the attempt-ledger manifest, repetition-scoped repeatability result,
repeatability-evidence manifest, resource-evidence manifest, and
human-adjudication manifest. They validate their typed scope, ordering, status, and
  subordinate-record relationships but remain inert. The five portable operation
  prerequisites are now implemented as well: operation policy, complete request
  projection, platform evidence, license evidence, and operation receipt. The inert
  `GenerationQualificationPhaseInterruptionRecordV1` companion is also implemented.
  Their
bounded canonical decoders reconstruct from exact typed relationships and trusted
expected inputs; serialized policy, request, assessment, and runner fields do not
become their own authority. The receipt accepts peak-zero `NotRequired` for
`Cancelled`, `DeadlineExceeded`, or `Failed` before managed authority acquisition,
and for `Completed` only with an exact rejected platform or license gate and skipped
phase manifests. Peak one requires passed or failed live finalization, and
  `Completed` cannot combine with failed finalization. The interruption record binds
  one noncompleted receipt to its exact operation policy, target, plan, suite, derived
  phase policy, phase, checkpoint, optional planned attempt, and closed reason. It is
  not a phase-manifest item and grants no execution, persistence, activation,
  qualification, or live-use authority. The compact
`GenerationQualificationRecordV1` is implemented with a strict canonical
nine-field encoding, internally derived status, complete trusted relationship
revalidation, and explicit rejection of incomplete all-completed or all-passed
prefixes as policy decisions. It is inert. The eval-owned
`VerifiedPassedRepeatabilityJoins` authority now binds each caller-supplied,
internally consistent Passed result to one distinct live opaque join in exact order,
retains those authorities, and performs mandatory fresh final validation across the
supplied subset. It grants no qualification authority. Canonical app-owned platform
and license assessment-policy authorities are
implemented with strict bounded encodings, empty production roots, and retained
structural denial states. Model-license control verification now produces a separate
structural live proof before explicit production promotion, and its root can be
assessed without minting launch authority. The app-owned platform and license
assessment compilers are implemented. Platform assessment consumes a noncloneable,
nonserializable, double-sampled current-host authority backed by the canonical
privacy-bounded `HostEnvironmentV1` and four typed projections; intrinsically
unsupported tuples and reviewed policy denial stay host-free. The model layer also
defines the typed English, plain UTF-8, whole-document generation-case request profile,
and the grounded crate exposes the shared byte-exact prompt renderer. The app also
implements the deterministic one-at-a-time request builder with preplanning
derivation, stable component and request identities, exact post-plan reconstruction,
and no public raw prompt or protection getter. Its streaming projection authority
compiles and retains one bounded request at a time. The eval-owned Draft -> Projected
-> Prepared state machine captures the absolute operation deadline before policy
construction, consumes the stream and app assessment authorities, materializes the
exact schema 8 generation-system and schema 9 plan foundations, then cold-validates
the plan under the schema 7 preregistration write lock. Prepared retains the complete
recursively checked foundation and both preregistration records as a nonserializable
pretraffic authority. It grants no launch, network, model, or
request-traffic API. A traffic-eligible Prepared state can now be consumed once into
the noncloneable, nonserializable `ActiveGenerationQualificationOperation`. The Active
owner retains the exact Prepared authority and one process-local live lifecycle and
brackets activation and revalidation with both normal deadline-aware checks and fresh
mandatory-finalizer checks. Its sole high-level strict judge method consumes exact
preregistered repetitions in order, validates the complete target, baseline, plan,
suite, eval, and app scope, and supplies the Prepared deadline and single lifecycle to
the managed schedule. Its strict candidate method consumes target and baseline
  attempts in exact plan and request-projection order under that same deadline and
  lifecycle. Active first checkpoints the exact prelaunch precursor and requires a new
  insertion before traffic; an exact replay is inert. Target attempts require Approved
  resource observation, baseline attempts use the compatibility observation shape, and
  failed attempts become durable before their ordinal is consumed and the operation
  terminalizes without retry. Active owns completed execution while it is pending.
  App-root-bound publication, bounded fresh readback, receipt compilation, atomic
  terminal metadata, and in-transaction bundle reacquisition all succeed before Active
  advances a successful durable ordinal. A private process-local subject binds Active
outcomes, batches, batch sets, paired judge handoffs, and judge joins, which rejects
same-scope authority replay across Active owners. Active retains target records only,
seals their exact plan-order prefix into one noncloneable attempt-ledger closure, and
refuses judge traffic until candidate settlement is complete and the ledger is sealed.
Rejected Prepared operations now terminalize without acquiring
managed authority or traffic into four exact skipped manifests, a peak-zero
`NotRequired` receipt, and the compact rejected qualification record. Canonical
resource and human-adjudication phase policies now have strict bounded structural
verification, domain-and-length-framed identities, and empty application-controlled
production roots. Distinct typed source-denial records bind the exact target, plan,
suite, and phase policy and can be the sole subordinate identity of a failed resource
or human manifest without claiming that either phase ran. App-owned denied-phase
compilers consume the exact verified policy once, retain the fixed operation and
borrowed scope, and freshly revalidate the resulting inert record and one-item
`Failed` manifest. These authorities grant no execution or traffic. A final compiler
may consume the resulting manifest only when phase ordering has legally reached that
phase. The Prepared authority also has a consuming fail-fast transition for a
source-denied resource or human policy. It retains both exact policy authorities,
the applicable standalone denial records, four empty `Skipped` manifests, and a
peak-zero `Failed` plus `NotRequired` receipt. It exposes no qualification record or
traffic method. The model layer now also has the first inert positive
resource-attempt result, which binds one completed target attempt and receipt to
full-precision provider, monotonic, worker high-water, payload-footprint, and ordered
exceeded-limit fields. The Linux runtime observer can obtain a
pidfd-and-start-token-bracketed kernel `VmHWM` value, and runtime attestation exposes
the exact verified total payload size separately from executable-code bytes. The
Ollama opt-in path inseparably owns the exact response, resident receipt, six-field
provider observation, response-head checkpoint, and retained-session subject. The
Approved-only app measurement authority consumes that composite, the exact worker
observation, cleanup-gated package, and freshly revalidated package leases. It derives
close-only and attempt timing, checked installed footprint, and strict ordered policy
exceedances, then retains only borrowed completion views behind a self-validating
nonportable snapshot. A distinct strict eval runner enforces the pretraffic clock
sequence, retains the exact worker and app authorities through cleanup, and constructs
the portable attempt result only after the candidate receipt exists. The ordinary
runner remains compatibility-preserving and rejects an uncompiled strict resource
closure. Strict batch sets reject mixed or missing observations and preserve exact
semantic-order results through A/B judge presentation and every freshly revalidated
repeatability join. The stronger complete Passed boundary now binds the exact Passed
attempt ledger and its operation-policy digest to one result for every frozen
repetition before revalidating the complete live join set. The resource compiler
accepts only that closure plus an app-owned Approved policy, independently rederives
strict exceedances, and emits no manifest for missing or invalid observations. The
strict runner preserves Prepared's one absolute operation deadline across launch,
preflight, generation, final observation, joins, and mandatory finalization. It is
not production-complete, and
production Approved roots remain empty. The eval-owned
`VerifiedGenerationQualification` compiler is implemented.

### Historical local real source-build validation

On 2026-08-26, the current workspace completed two fresh controlled builds of the
frozen Ollama v0.32.15 Linux CPU candidate. Each exported tree contains 42 files and
112,538,256 regular-file bytes. Independent file-record manifests are equal and hash
to `cf64e48d470105ee2eaaea41c5d58946952e2fe039e5f0aecafdc37c51d008df`.
Independent Linux path, type, mode, and size manifests are equal and hash to
`54ac56462915b9f61c18bcd3aed5eab1217660d2cb6c9d8dffc527b289ce4f8f`.

The source-input artifact-set ID is
`2433b585dccd20c05a08635ead686a46c68aa1761ce9392cd9ec29e56bfc1317`.
The build-plan digest is
`a2335e020eab27f979a49068be91b1126eaf91265ffae6df87cda00f4818142c`.
The byte-identical runtime artifact-set ID is
`73b9a15f695836743572813537cafc73748366c91b0db5a440aaa3a959d04092`,
and its reconstructed runtime-package manifest ID is
`60c3aa6bdd7ff9bec4274eb9c0ad88e0e88b19a636322a1946712384095062a4`.
The durable evidence artifact-set ID is
`54c861ef10e4e4f912bfa1759c697a62937b69b79c9922407112dd9ef6ddf440`.
The publisher reacquired the evidence after no-replace publication, and a separately
built read-only verifier reacquired and fully rehashed it again. A later workspace
build-cache cleanup removed that local ext4 image and its target-owned bundle and
outputs. A hardened v16 attempt then recovered the exact 17-file, 1,935,956,001-byte
frozen input tree from its private namespace, but failed closed when the cleanup
removed its retained host output directories. No current durable build evidence is
available for admission. A fresh typed-receipt build, publication, and independent
reacquisition are required. Both production allowlists remain empty.

The literal semantic evaluator accepts only an identical case-folded alphanumeric
and newline-token sequence. Punctuation can change. Lexical content, newline
placement, unsafe controls, protected values, or structure cannot.

Typed claim evidence binds each bounded extraction to an exact unit, text digest,
extractor-manifest digest, completion state, confidence policy, and canonical evidence
digest. The deterministic comparator accepts only complete compatible sets, rejects an
empty nontrivial source extraction, retains unknown and below-threshold counts, and
binds the aggregate to both exact evidence sets. Extraction is not implemented and
remains probabilistic when added; comparison evidence is not semantic proof.

Inference capability discovery now lists sorted, unique schema digests instead of a
generic structured-output Boolean. Grounded generation and evaluation require an
exact digest match before backend work. The structured-completion port returns only
one bounded complete JSON value after exact artifact checks; its request and response
debug views omit prompt and generated content. The model domain now has a distinct,
inert claim-extraction artifact role. The current Ollama implementation still admits
only generation and the existing candidate schema. The claim-output contract and
an inert extractor manifest now exist. Ollama discovery still refuses that
digest. An application pair-extraction service can call a backend twice and
compare the results. Completed comparison evidence can be joined onto the
engine's informational shadow gate for candidate-check and grounded
transactions. The join is skipped when the backend does not admit the claim
contract, the payload is unusable, or extraction is incomplete. A claim
conflict cannot reject a candidate that already passed the hard gates. The
join has no activation path or product authority. An independent
`rewrite-eval` calibration runner assigns fixture claim identities, compares
them separately from generation, and records whether attaching that
informational shadow changed hard-gate acceptance. It cannot promote a claim
result into a hard gate. Qualification schema v1 explicitly rejects claim
extraction, and its activation APIs cannot accept the separate v2 identifier or record.

The model domain now also represents a canonical, path-bounded artifact set;
content-addressed runtime-build and effective-state records; and an effective-package
evidence records that join those exact identities. Version 1 requires one canonical
purpose set for every artifact member. Additive version 2 distinguishes effective,
evidence-only, dual-use, and positively excluded members with typed roles. When
multiple logical paths share one `ArtifactId`, version 2 requires every effective
path to carry the same union of output-affecting purposes while evidence roles remain
path-specific. Both versions bind completeness, acquisition, license review,
transformation disposition, runtime load closure, and exclusion and isolation
evidence. Their private fields, byte-bounded relationship-aware decoding, closed
vocabularies, fixed canonical encoding, and frozen digests make identity comparisons
portable across Windows, macOS, and Linux. These records are inert evidence
vocabulary. They do not attest a live process, prove that supplied evidence is true
or complete, authorize a role, or upgrade a v1 qualification.

Additive semantic package contracts now distinguish an exact runtime package from
an exact model package. Runtime members have complete static roles and load policy;
model members bind weights, tokenizer, prompt templates, parameters, license, source,
and transformation evidence. Evidence roles alone do not imply output influence;
shared byte identities still inherit every actual output-affecting purpose. A
native-load observation separately binds one retained process witness to
the exact reviewed runtime package and observed executable mappings. Linux can build
that observation from retained package-member file objects and `/proc/PID/map_files`
under strict limits. Windows returns unsupported because its admitted public mapping
APIs do not bind a mapped section to an exact retained file object. macOS returns
unsupported. These records remain evidence, not activation or qualification.

Qualification v2 is a separate, inert, content-addressed record for exactly the
claim-extraction role. It binds the artifact set, effective-package evidence, runtime
build, effective state, source and context ceilings, prompt, claim-output and
claim-operation contracts, request and threshold policies, language policy, hardware
envelope, qualification suite, retained result evidence, license decision, and
qualification outcome. Its bounded decoder reloads and rechecks all four subject
records. It has no `authorizes` method and cannot enter existing v1 activation or
recovery. SQLite schema 4 persists the five immutable evidence records
in separate tables and adds a bounded installed-set table with a unique portable
set-root key and distinct positive generation. Schema 5 adds a separate
artifact-set removal journal. Schema 6 adds immutable runtime-package,
model-package, and native-load tables with relationship foreign keys. Schema 7 adds
only the immutable generation-qualification operation-policy and request-projection
preregistration tables and preserves every earlier record byte-for-byte. Migration
creates all additive tables empty and never infers package, load, installation, or
authority evidence from legacy state. Every dependent
write and read reloads canonical record bytes,
recomputes indexed identities, and recursively cross-checks the complete subject. The
v1 tables and serialized records remain unchanged, and migration grants no authority.
The installed-set record is structural persistence only. It does not prove that the
root or member bytes exist, grant a lease, attest a runtime, qualify a package, or
authorize claim extraction. A lease is a separate verified operation that reads that
record and independently reverifies the managed bytes. The application now writes it only after an exact local
folder import verifies and publishes every manifest member under the content-derived
managed root. That observation does not turn the durable record into authority.
Package leases and the inert installed-Ollama import consume managed-set state, but
no user-facing generation path consumes it yet.
The application and CLI now expose migration only as an explicit confirmed operation
against an initialized repository. A current schema is an exact no-op. A supported
older schema is inspected under both exclusive lifecycle locks and one retained
SQLite write reservation. SQLite copies that locked logical state, including committed
WAL frames, into a bounded rollback-mode snapshot and serializes it into the exact held
repository file. Retonr re-reads and integrity-checks the same file handle, synchronizes
the file and directory, and then commits the supported migration within that same
reservation. The result reports the exact source and target schemas plus an opaque
retained backup key. Ordinary repository commands remain exact-schema and never
migrate implicitly.

## Evidence closure and folder lint batch

The application exposes `RuntimeAdmissionEvidenceBundleVerifier` and a retained
`RuntimeAdmissionEvidenceBundleLease`. The verifier pins an existing local root,
requires the fixed twelve evidence members, four directories, and canonical
artifact-set manifest, and independently rehashes every bounded member. It parses
the canonical foundation, derives the tree plan, and checks named and retained
root identity. Member access freshly revalidates the complete tree and rejects
drift. The aggregate ceiling includes the manifest bytes. Other evidence members
remain opaque snapshots: this byte closure does not validate their semantic
relationships, adjudicate controls, publish a bundle, or grant admission authority.

The evaluation operation exposes `persist_target_receipt_set` after the complete
candidate sequence has settled and the target ledger is sealed as Passed. It
requires the batch set and ledger to belong to the same live operation, rebuilds
the exact target repetition's receipt set in semantic suite order, compares the
complete live record, writes schema 14, and independently reads the canonical row
back. Batch and Prepared final validation run with fresh uncancelled tokens even
after a publication failure. A stored row remains inert if later validation fails.
This closes the target receipt-set settlement seam. Its successor batch is recorded
in [durable evaluation and folder checks](planning/0.2-durable-evaluation-and-folder-checks.md).

The CLI's read-only directory lint behavior and limits are recorded below. The
[batch execution plan](planning/0.2-evidence-and-cli-batch.md) records the ownership,
budget, verification requirements, and following work.

### Paired-folder candidate checks and discovery budgets

The CLI accepts `check SOURCE_ROOT CANDIDATE_ROOT --recursive --dry-run` for two
separate nonoverlapping directories. It joins regular UTF-8 documents by exact,
case-sensitive relative path and runs the existing candidate-check service for
each complete pair. Reports retain normal per-document fidelity records and expose
missing, unsupported, carrier-bearing, and skipped counterparts. No document,
backup, diff, or trace is written. Output and mutation flags are refused.

Each root's discovery enforces a 64 MiB raw-byte budget while inspecting files,
including unsupported encodings, in addition to the existing 4,096-entry and
eight-level ceilings. Checked source/candidate pairs share a separate 64 MiB byte
budget, with bounded remaining-byte reads and discovery-digest coherence checks.
Pair reads reject indirect parents, nonregular files, and multiply linked files.
`--fail-on-abstain` returns exit 3 for an abstained result or incomplete coverage,
including unmatched and skipped entries. Limits return exit 4 before report
publication. Folder inputs remain unchanged.

`check` reports `changed_token_pct` and `changed_char_pct` for the candidate
against the source, including when the check abstains and returns the original
bytes. The share compares word occurrences. A pure reordering of the same words
measures as no change, and alphanumeric token gates still apply. Rounding is half
up. `--max-change-pct` abstains with `change_budget_exceeded` when either
percentage is greater than the requested value. The flag is off unless set.
`--style-sample` pools up to 16 authorized samples, bounded by the same 16 MiB
input ceiling, and reports a style-feature distance. The samples are not stored
and their text is not copied into the report. The distance has no acceptance or
ranking authority. No profile command name is assigned here.

### Retained CLI file input

Bounded file reads now retain and validate the opened regular file around the
read. Unix regular-file opens use nonblocking mode so a FIFO substituted after a
regular-file observation cannot wait for a writer. Directory reads pin the selected
real root, resolve ancestry above that root, and open descendants with retained
parent handles and no link following. Windows checks reparse points and retains
strict file and directory handles without delete sharing. Ordinary single-file
symlink inputs and standard input retain their existing behavior.

Named and held identity, size, timestamps, and link state are compared before and
after bounded reads. Paired-folder reads continue to require one link and the
discovery digest. Replacement verification freshly checks exact staging bytes
immediately before rename. Detected drift returns a content-free, retryable
concurrent-modification error; unrelated operating-system interruptions retain
their existing input-error classification. These checks do not establish atomic
filesystem snapshots or exclude concurrent writes.

The Windows all-feature CLI suite passed 212 tests, including retained-reader and
staging substitution regressions. Linux-only fixtures also cover regular-file
replacement with a FIFO and identity-changing ancestor substitution.

### Initial runtime evidence assembly and publication

The application exposes `RuntimeAdmissionEvidenceAssemblyCompiler` and
`RuntimeAdmissionEvidenceAssemblyPublisher`. Compilation verifies the foundation's
complete subject binding against a retained byte-identical source-build evidence
lease, checks the exact eleven nonfoundation purposes and complete byte ceilings,
and snapshots the fixed twelve-member closure with a derived canonical manifest.

Publication revalidates the source foundation, refuses source/destination overlap
and existing destinations, writes only bounded immutable snapshot bytes into owned
staging, independently verifies and synchronizes the tree, and commits with an
atomic no-replace rename. Fresh retained readback compares the manifest and
foundation and rehashes the closure. Source finalization uses an independent
uncancelled token; cancellation is sampled again before successful return. Errors
distinguish cleanup and source-finalization failures and a committed inert root
whose final verification failed.

These APIs create a durable byte root, not a semantic admission result. The eleven
caller-selected control, execution, review, and policy members remain opaque.
Compilation does not derive passed controls, an all-pass review, or a production
policy entry. Their semantic composition and the real candidate's fresh controlled
build remain required. The production runtime allowlists are unchanged and empty.

On 2026-09-30, the forced privileged, networkless Linux controlled-build fixture
also exercised the public assembly compiler and publisher through a cold-reacquired
retained source-build lease. Exact opaque-member readback, cancellation before
publication, existing-destination refusal, and changed-member cold-readback
rejection passed. This is retained synthetic source-build composition, not a real
runtime candidate build or admission result.

### Managed runtime observations before review

`RuntimeAdmissionRunner::observe_managed_final_and_close` returns canonical
native-load and managed-final observation records only after the consuming managed
lifecycle completes cleanup and independent runtime-package revalidation. It
preserves the actual cloud-review status, including `Unreviewed`, and exposes no
Passed cloud or startup control, admission, or production policy authority. The
existing reviewed-only verification route retains its separate approval gate.

Both final-operation routes and native discovery run fresh cleanup and fresh
package checks even when the primary operation or another finalizer fails. Error
classes preserve independent failures, and cancellation is sampled after these
mandatory checks. Canonical observation verification reparses and compares exact
foundation, package, frozen-native, and observed facts. Twenty-three focused
Windows runner tests passed, including the primary/cleanup/package failure matrix,
late cancellation, unreviewed status preservation, and canonical record mutations.
A real managed runtime observation run remains required.

### Active deterministic evaluation settlement

`persist_candidate_deterministic_evaluation` requires current target and baseline
batch sets from the same Active operation and retained exact case material. It
compares complete Prepared plan, suite, systems, repetition, selection policy, and
planned attempts, then independently reconstructs the target set from the Passed
sealed ledger. Baseline authority comes from its live same-subject batch set over
the exact Prepared scope; there is no separate retained baseline ledger.

The existing deterministic compiler derives the evaluation record. Both Passed
and Failed records are valid evidence. The bridge commits the exact target and
baseline receipt sets independently before the schema-15 evaluation transaction,
then performs fresh canonical readback. A later evaluation or finalization failure
can leave inert parent rows. It cannot return a settled result or confer
qualification. Target, baseline, case-material, and Prepared finalization run
independently with fresh uncancelled tokens; the original deadline and cancellation
are sampled afterward. Replay is idempotent, and corrupt or substituted rows fail
closed. The final `VerifiedGenerationQualification` compiler is implemented.

### Active managed judge cohort settlement

`persist_candidate_judge_execution` derives the exact seven-record schema-12 cohort
from the retained judge handoff and managed execution package. The Active owner
requires the join's private process-local subject and exact successful execution
identity, settled candidates, the Passed sealed target ledger, complete Prepared
systems and repetition, and current exact case material. Copied portable records
cannot authorize publication. New settlements follow preregistered repetition
order; prior successfully settled joins may replay the immutable cohort.

Deterministic facts are freshly recompiled from live candidate/material owners,
and managed receipt facts derive from the retained execution package. Before the
atomic judge transaction, exact target and baseline receipt sets and the
deterministic evaluation must cold-read from schemas 14 and 15. Independent typed
canonical readback checks every cohort record. Join and Prepared finalizers run
with fresh uncancelled contexts even after another failure, followed by the
original deadline-first cancellation gate. Substantive failure terminalizes the
Active owner; stored records remain inert and confer no qualification.

Focused synthetic authorities exercised the real store's insert, cold reopen and
replay, missing-parent refusal, seven-table rollback, corrupt bytes, unexecuted or
foreign joins, live-source drift, and cancellation paths. Those fixtures do not
establish a real judge model run. Terminal qualification, reviewed policy
relationships, and a qualified real runtime/model combination remain required.

## Durable evidence schema history

Schema 20 is the current repository schema. It preserves the preceding contracts
and supports explicit, backup-backed migration from schemas 1 through 19. Ordinary
commands require the exact supported schema and never migrate implicitly.

| Schema | Added evidence and write boundary |
| --- | --- |
| 6 | Artifact lifecycle, runtime and model packages, and evidence contracts |
| 7 | Atomic operation-policy and complete-request preregistration |
| 8 | Atomic effective-package V2 and generation-system foundation |
| 9 | Portable qualification plan and case foundation with recursive cold readback |
| 10 | Pretraffic candidate checkpoint and atomic completed-or-failed terminal closure |
| 11 | Platform and license evidence, attempt ledger, phase manifests, operation receipt, and interruption in one terminal-evidence cohort; successful target attempt ledgers and complete repeatability phase manifests are implemented; Passed repetition results use schema 16 |
| 12 | Judge plans, schedules, requests, responses, observations, managed receipts, and candidate joins in one seven-row cohort |
| 13 | Resource-attempt results and resource or human-adjudication policy denials, each written separately |
| 14 | One candidate-generation receipt set |
| 15 | One candidate deterministic evaluation |
| 16 | One repeatability terminal result |
| 17 | One generation-qualification record |
| 18 | One generation-qualification invalidation |
| 19 | One generation-qualification selection |
| 20 | Generation activation decisions and single-slot active generation binding, with cold read-only verification and legacy v1 generation deauthorization |

Each listed cohort or individual write uses one immediate transaction. Canonical
readback and relationship validation remain required. A stored record grants no
qualification, activation, or live-use authority and cannot reconstruct a live
operation. The final eval-owned `VerifiedGenerationQualification` compiler is implemented.

## Verification

The complete current trust-chain slice is held to these repository gates:

```console
cargo fmt --all -- --check
cargo check --locked --workspace --all-targets --all-features
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo test --locked --workspace --all-features --no-fail-fast
cargo llvm-cov --locked --workspace --all-features --fail-under-lines 80
cargo doc --locked --workspace --all-features --no-deps
cargo clippy -p rewrite-runtime-attestor --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo clippy -p rewrite-runtime-attestor --all-targets --target aarch64-apple-darwin -- -D warnings
cargo deny check
cargo audit --db target/advisory-db-clean
npm run lint:markdown
pwsh -NoProfile -File scripts/check-repository.ps1
cargo +nightly check --locked --manifest-path fuzz/Cargo.toml --bins
cargo build --locked --workspace --release
```

Exact test and coverage totals are intentionally not copied from the previous
schema-5 checkpoint because the trust-chain slice adds target-specific crates and
fixtures. The release evidence is the passing workflow for the merged revision, not
a count embedded before that workflow finishes. Linux-native CI exercises SOCK_DIAG,
managed namespaces, retained launch, namespace-local attestation, and native-load
fixtures. An uncontrolled hosted test may accept only the exact typed access-denied
result when proc policy blocks the required observation. A separate mandatory
networkless container gate drops all capabilities, sets no-new-privileges, runs as the
caller UID, and requires the managed attestor tests to exercise their native success
path. A separate networkless live-worker gate starts as root with only `CAP_SETPCAP`
and `CAP_CHECKPOINT_RESTORE`; the latter permits exact `/proc/<pid>/map_files`
observation. It drops both capabilities before worker execution and requires the exact worker,
static native closure, private GGUF mapping, stable reobservation, and post-exit
rejection path. A privileged networkless gate also executes the retained two-attempt build,
durable no-replace publication, independent reacquisition, blocked schema-2 review
compilation and verification, and drift rejection path. The coverage job runs both
attestor paths and the privileged path with the same LLVM profile as the workspace suite before enforcing
the 80 percent line floor. Windows and macOS exercise their exact supported and
unsupported contracts. Warnings are treated as errors. The local nightly check only
type-checks fuzz targets on Windows; Linux CI runs the bounded sanitizer-backed fuzz
smoke.

The retained public-main workflow baseline is
`6a9a00bc1af7181fae6489f5856653ccc7c5bb4b`. Its
[quality workflow](https://github.com/blisspixel/retonr/actions/runs/32615625101)
and [snapshot workflow](https://github.com/blisspixel/retonr/actions/runs/32615998005)
passed for that exact revision. These runs verify the implemented trust-chain and
snapshot contracts; they do not admit a runtime or qualify generation. They predate
the uncommitted controlled-build capability ABI 2 work described below and do not
verify that newer boundary.

## Runtime trust support matrix

| Capability | Linux | Windows | macOS |
| --- | --- | --- | --- |
| Attached listener and retained connection observation | Supported when socket, process, and descriptor visibility is complete; observation-only | Supported through documented owner-PID tables; observation-only | Unsupported |
| Managed prelaunch isolation and process attestation | Supported when unprivileged user, network, and PID namespaces and required process visibility are available | Unsupported | Unsupported |
| Controlled source-build execution | Supported only when user, network, PID, and mount namespaces, Landlock ABI 3, mount operations, and complete proc namespace visibility are available; the parent verifies and seals exact helper bytes before the first probe, and capability ABI 2 copies exact retained-file declarations into a digest-verified, read-only private input tree. It provides exact `/dev/null` access, uses a distinct quota-bounded private tmpfs output, denies target access to the caller input root and retained host output, and requires helper tree commitment, verified host export, and application rehash | Unsupported | Unsupported |
| Exact native-load binding to retained package objects | Supported for exact permitted packaged mappings plus independently verified frozen external components | Unsupported | Unsupported |
| Managed runtime-build and effective-state observation | Supported as inert evidence after successful managed package, process, native-load, retained generation, and exact leaf cross-validation. The portable identity binds reviewed runtime and model content, closed launch and input policy, actual server and worker component closures, normalized worker configuration, platform profile, CPU execution class, and effective context. A separate live join binds attempt-specific process, installation, request, response, residency, kernel, mapping, and reobservation evidence. Cleanup and both package revalidations complete before return | Unsupported | Unsupported |
| Qualified managed generation | Not implemented | Unsupported | Unsupported |

Support in this table describes the individual infrastructure contract, not model
qualification. Attached evidence is observation-only on every platform. Linux
managed evidence is also inert. The current read-only preflight composes the runtime
package, provider, isolation, native-load, and transport side and can construct a typed
runtime-build identity. A separate dual-gated operation retains that boundary through
one structured completion and joins the static model binding and runtime-reported
residency before cleanup. Empty cloud-disable and exact package-and-worker generation
allowlists both block the operation before launch. The operation constructs a
portable inert effective runtime state and a distinct attempt-bound live join before
cleanup, then releases them only after both package leases are revalidated. The
separate transport-only judge receipt cannot create the managed join. The managed
candidate-judge chain instead derives its durable receipt from the released app
schedule authority and full managed preflight. The resulting state, receipt, triage,
and opaque join prove neither model use, formal placement, handler execution,
semantics, nor qualification.

## Deliberate limitations

- The current CLI checks a supplied candidate and administers exact local artifact
  files. `inspect` inventories one source or directory before rewrite. It reports
  encoding, BOM, newline kind, control-class counts, and sibling `.c2pa` or
  `.xmp` presence. Hidden names, `target`, `node_modules`, and symlinks are
  skipped with reasons. Without `--recursive`, child directories are skipped.
  With `--recursive`, the walk is bounded, does not follow links, and uses
  portable `/` relative paths. A UTF-8 BOM plus variation selectors is
  `possible`, not a valid Content Credential. External references are
  `not_checked`. The command does not strip bytes. `model list` and `model inspect`
  are read-only: they do not qualify,
  activate, download, or treat a report as mutation authority.
  `model device-evidence` (`fitr`) reads optional
  `fitr.retonr.evidence.v1` without a repository. It reports device
  measurement only. `qualified` stays false. Host names, config paths, and
  result paths stay out of the report. The 64 KiB document boundary is joined
  by per-field text and collection bounds, unique served capabilities, positive
  memory measurements, and refusal of terminal-affecting forwarded text.
  Need states are PASS, FAIL, SKIP, n/a, BLKD, and INCONCLUSIVE. An unsupported
  state names `needs.<name>.state` when the name and state are short safe tokens.
  Missing fitr is not an error.
  `rewrite` accepts one source file or standard input under the same
  output and inspection policy as `check`, including `--diff`, `--dry-run`,
  and `--trace`. A directory source is a dry-run destination manifest:
  `--output-dir` is required, `--recursive` is bounded, collisions are
  refused, and the output root cannot nest with the source. Existing ancestors
  are resolved before the root comparison, so a link or path-case alias cannot
  hide nesting. A dangling destination link is a collision rather than a
  planned output. No files are written. Optional `--data-dir` inspects an existing repository for an
  active generation binding. Optional `--artifact-id` must match that binding.
  When the recovered qualification names the retained fake backend, `rewrite`
  attaches in-process conformance, generates an identity candidate, and runs
  the common gates. It does not start a runtime, pull a model, or use the
  network. Without a selected qualified local artifact it exits 3 as a policy
  refusal and writes no output. `--clipboard` and `--copy-output` also exit 3
  before any file or clipboard access, with reason `clipboard_unavailable`.
  The command does not read or write the clipboard. Paste and copy-back stay
  unavailable until wave 10 qualifies a local model. Any other recovered backend still fails closed. A recovered binding
  is not activation, a lease, or a qualification producer.
- `check` accepts either document from standard input, read to end of file without
  trimming, and preserves the byte order mark, newline kind, blank lines, surrounding
  whitespace, and final-newline state exactly. Both documents cannot share one stream.
  `--output` writes the accepted bytes, or the exact original after an abstention, to
  a new file that must not already exist, or to standard output, which moves the
  report to standard error. `--in-place` (`-i`) retains a sibling
  `<name>.retonr-backup` that must not already exist, then replaces a regular
  source file after same-directory staging. Standard input, `--output`, and
  symlinks are refused. A source with hard-link aliases is also refused so another
  path cannot be mutated indirectly. The commit rechecks the exact source bytes
  after validation, including the unchanged path, and checks the regular-file,
  single-link, and byte identity again immediately before replacement. Detected
  drift returns retryable `concurrent_modification` instead of reporting an
  unchanged or completed write. Unchanged accepted bytes leave the source untouched.
  A requested new output, backup, staging, or trace path treats every existing
  filesystem entry, including a dangling link, as reserved. A missing output parent
  is rejected before non-dry-run document work; dry-run output remains hypothetical.
  Text is the default. `--format json` or `RETONR_FORMAT=json` selects JSON. A pipe does not change the default. `-f` selects either.
  Text check and lint reports, including directory reports, lead with a verdict and wrap to the terminal width. A check ends with a fidelity receipt. JSON keeps the versioned envelope.
  `--data-dir` is also `-D` or `RETONR_DATA_DIR`.
  Exact bytes reach a terminal only after the
  `--raw-terminal --yes` double opt-in and a warning. Without that double opt-in,
  a terminal receives escaped interactive rendering that neutralizes ANSI, OSC,
  C0, C1, carriage-return, hyperlink, clipboard, bidi, and invisible-control
  effects. Either flag alone stays escaped. `--diff` writes an escaped
  linear comparison of source and accepted output to standard error. `--dry-run`
  computes the report without creating `--output` or replacing the source.
  Untrusted inline report fields, including paths, backup names, artifact metadata,
  and optional device evidence, use single-line visible escapes. Structured JSON
  encodes the same terminal-affecting Unicode as JSON escapes without changing its
  decoded values.
  Cancellation is checked again at the final cooperative boundary before document
  output. `--trace` writes the redacted rewrite record to a new file. Before model or
  document work, a trace request rejects an existing path, a missing parent, and a
  path reserved by the same non-dry-run document transaction. Exclusive creation is
  still enforced when the trace is written because preflight does not eliminate a
  later filesystem race.
- Deterministic editorial lint, its rule catalog, and 120 synthetic editorial
  fixtures across five groups are implemented. `lint` reports one document or
  compares one source with one candidate. A directory input reports sorted
  per-document findings and skipped entries; `--recursive` (`-r`) opts into the
  existing depth-8, 4,096-entry discovery envelope. Hidden entries, ignored build
  directories, links, and unsupported encodings are skipped with reasons. Each
  document is bounded to 16 MiB and its bytes are checked against the discovery
  digest before linting. Folder lint also caps linted UTF-8 content at 64 MiB and
  accumulated findings at 16,384; exceeding either ceiling refuses the report.
  Directory input cannot be paired with `--candidate`;
  `--recursive` requires a directory. Findings with `--fail-on-findings` return
  exit code 3; comparative lint returns it only for introduced findings. Reports
  use the shared safe text and JSON rendering, and lint never writes source files.
  Comparative reports account for repeated findings by rule, evidence, and
  occurrence with multiplicity, so removing two of three equal defects reports
  two resolved and one retained. Occurrence indices saturate at `u16::MAX` while
  retaining every finding and its multiplicity. Dense punctuation matching avoids
  repeated prefix scans and checks quoted contexts through a sorted index.
  The engine uses deterministic finding counts in candidate ranking after hard
  fidelity gates. This behavior is not model or semantic qualification.
  Each finding includes the family id and a phrase span (byte range, line, and
  column). Text output prints the location and escapes the evidence. Families
  that began as one sentence also match a bounded variant without a second
  finding on the original sentence. Dashes (U+2014, U+2013, and ` -- `), a
  bounded emoji set, stacked single-token tricolons, and contrastive formulas
  use a short-document floor and a per-1,000-word rate. Contrastive formulas
  include "not just/merely/only" closed by ", but", "; but", "; it is",
  ", it's", or ", it is", and a short article phrase such as
  "it's not a cache, it's". "It is not ready, it is late" stays unmatched.
  Empty-significance phrases include "a testament to", "plays a crucial role",
  "plays a pivotal role", and "plays a critical role". Scene-setting also
  matches "in the ever-evolving" or "in an increasingly" before landscape,
  era, climate, or world, plus "in this day and age" and
  "as we navigate the complexities". "The ever-evolving requirements list"
  stays unmatched. A comma-led "highlighting the importance",
  "underscoring the importance", or "reflecting a broader" is empty
  significance. ", improving performance" stays unmatched.
  A generic close also matches "the future is bright" and "only time will tell".
  The longer corpus sentence keeps one finding. A quoted slogan stays unmatched.
  A canned transition also matches "having said that" and "with that being said".
  Throat-clearing also matches "it is worth mentioning that" and
  "it's worth mentioning that". "It is worth mentioning the cache size" stays
  unmatched. Puffery also matches "unlock the power of". Vague attribution
  also matches "experts agree that" and "it is widely believed that".
  Redundant qualifiers also match "each and every" and "first and foremost".
  Throat-clearing also matches "needless to say" and "it goes without saying".
  Circumlocution also matches "for all intents and purposes". "In the event
  that" and "in order to" stay unmatched.
  A canned transition also matches "be that as it may". Throat-clearing also
  matches "it bears mentioning that". Circumlocution also matches "in spite of
  the fact that" and "until such time as". "Be that as it was", "it bears
  mentioning the cache size", "in spite of the delay", and "until such time"
  stay unmatched.
  Circumlocution also matches "in light of the fact that" and "at the present
  time". "In light of the delay" and "at the present" stay unmatched.
  Emoji matching is that block list, not the
  Unicode emoji property.
  Folded residue also matches `delves into` and a sentence-final `Let's dive in`
  or `lets dive in`. It does not match past-tense `delved into`, a name such as
  `Delves`, a bare `dive into`, or `dive in` followed by another word.
  The catalog now includes the eight model-impression families and the ten
  assistant-residue families from the checked-in editorial corpora. Each is a
  phrase or a small closed shape, with a paired clean control. Quoted phrases
  stay unmatched. Sycophantic affirmation also matches `You're absolutely right`.
  An unasked follow-up also matches `If you'd like, I can also`. A curly
  apostrophe matches those phrases. Empty both-sides framing also matches a
  sentence-start `On the one hand`. `You are right that` stays unmatched.
  `As an AI language model` is `assistant_role_disclaimer`.
  Eight prose families are catalog rules: `due to the fact that` and
  `at this point in time`, the stack `may possibly suggest`,
  `is a term used to describe`, `in this section we will explore`, a label
  that restates itself, `everyone knows that`, a pileup of canned disclaimers,
  and three anaphoric openers such as `This means`. One canned disclaimer
  stays quiet. Two anaphoric openers stay quiet. The other twelve families in
  `editorial_prose_v1.json` stay annotated, including nominalization, noun
  stacks, expletive openers, participial benefits, cadence, heading inflation,
  unsourced quantities beyond the shipped phrase `Studies show`, absolute
  stacks, bare time words, elegant variation, copula substitutes, and keyword
  echo. None of these families is an authorship or detector score.
  `crates/eval/fixtures/lint_held_out.json` reports per-family recall and a
  false-positive rate for an independent set. Those rates are not an
  authorship or detector score.
  A separate writing-sample library holds licensed pre-2018
  human excerpts and synthetic model-style impressions. A research-only watermark file
  refuses style-as-mark folklore and does not contain generated marks.
- `check` and `rewrite` accept only UTF-8 plain-text documents up to 16 MiB.
  A non-UTF-8 `lint` or `check` input exits 1, names the path and input role,
  and says to save the file as UTF-8 or run `retonr inspect`.
- Durable artifact lifecycle state, bounded single-file staging recovery, pinned single-file
  offline import, read-only managed-byte inventory, selected single-artifact orphan
  reconciliation, crash-recoverable inactive removal, and runtime artifact leases
  are implemented. Inventory verifies registered files,
  reports manifest-only state, and identifies orphan candidates and conflicts without
  mutation. Reconciliation requires one exact manifest, ignores earlier inventory
  evidence as authority, reacquires the exclusive lifecycle lock, and reverifies the
  current canonical file before atomically inserting any missing exact manifest and
  installation records or confirming that both existing records match. Removal
  selects one exact installation generation, rejects active or aliased
  bytes, journals preparation before deletion, resumes after interruption, and uses
  generation ordering so an old retry cannot delete a reinstall. The runtime lease
  boundary verifies current durable state and bytes, then retains the shared
  lifecycle lock and file handle until use ends. No user-facing runtime operation
  uses that single-file lease yet. Exact manifest-driven artifact-set folder import is implemented at the
  application boundary and exposed as offline `model import-set`. The command
  verifies the complete local source tree, publishes the whole content-derived set
  root, and records only inert structural installation state. It does not qualify,
  activate, lease, or execute the set. Read-only `inventory-set` inspects managed
  set roots under the shared lifecycle lock, reports registered tree status,
  manifest-only set state, verified orphan set roots, tree conflicts, oversized
  planned trees, and aggregate unexpected set-root counts, and never creates,
  repairs, or removes anything. The report does not grant a lease, qualify a
  package, or authorize a role. Selected `reconcile-set` accepts one exact set
  manifest, ignores earlier inventory evidence as authority, reacquires the
  exclusive lifecycle lock, and reverifies the current canonical set tree before
  atomically inserting any missing exact set-manifest and installation records or
  confirming that both existing records match. It does not copy, replace, repair,
  delete, qualify, or activate the set. Selected `remove-set` accepts one exact
  set installation generation, ignores earlier inventory evidence as authority,
  reacquires the exclusive lifecycle lock, and reverifies the current canonical
  set tree before journaling preparation, deleting the verified tree, and
  completing the journal. Exact prepared set removals resume through
  `recover-set-removal` without callbacks or cancellation. A later exact reimport
  uses the next generation so an old retry cannot delete the reinstall. Set
  removal does not qualify, activate, lease, or grant role authority.
  Single-file `inventory`, `reconcile`, and `remove`
  do not inspect or mutate managed sets. Set `inventory-set`, `reconcile-set`,
  `remove-set`, and `recover-set-removal`
  do not inspect or mutate single-file artifacts. A repository-owned
  artifact-set lease reverifies the complete registered tree under the shared
  repository and storage lifecycle locks and retains that boundary for its lifetime,
  so exclusive operations fail while it is live. Package attestation and the inert
  installed-Ollama import use managed-set boundaries, but no user-facing runtime
  operation does. Downloads,
  runtime-native pulls, bulk reconciliation, orphan deletion, runtime commands, and
  exact real-artifact qualification are not implemented. Effective-package evidence
  and qualification v2 have durable inert persistence but no production evidence
  producer, activation path, or CLI surface. An application-owned managed-process
  attestor can hash one live regular entrypoint, bind `RuntimeBuildIdentity` and
  `EffectiveRuntimeState`, and optionally persist those inert records. It does not
  activate a role, admit observed-only Ollama identity, or enable claim extraction.
  A newer static package service retains exact runtime code-member objects and model
  bytes but also grants no runtime authority. An offline installed-Ollama import
  reconstructs only the admitted manifest-v2 and GGUF-v3 package shape, publishes a
  canonical six-member managed set, and persists and reads back its inert model
  package. A separate offline reviewed-runtime import reconstructs one Linux x86_64
  GNU libc Ollama runtime package from a caller-supplied layout and member tree,
  requires the observed regular files to equal the declared members, publishes that
  set, and persists and reads back its inert runtime-package manifest. The layout
  requires one generation-worker executable and one isolation helper. The helper is
  stored as helper-executable evidence that must not be code-loaded. A transformed
  package must bind its exact source artifact set, tool, parameters, bounded log, and
  one transformation-record member. A direct bridge can also import only the exact
  byte-identical primary package from a retained controlled-build evidence closure. It
  rehashes only declared members, revalidates the retained closure immediately before
  no-replace publication and after durable package readback, and excludes build-only
  evidence from the managed runtime set. None of these imports has a CLI surface. None
  qualifies, activates,
  leases, loads, executes, or admits a runtime to the empty production cloud-disable
  allowlist. A separate evaluation library can bind one such model import to one exact
  verified idle Ollama v0.32.15 inventory and model-details observation. It requires
  the production backend identity `ollama_native` and reviewed source revision
  `b7871fc0d1d82fe109536efa3e0e8e411c766c75`. The version-scoped
  relationship checks the raw manifest digest, the exact config-plus-layers inventory
  size, GGUF, license, format, and a unique template match. The binding must consume
  the opaque, nonserializable receipt issued by the exact preflight runner for the
  plan and report. It proves only that static import-to-inventory relationship; model
  loaded, model used, application handler, effective identity, and qualification
  remain false. It also has no CLI surface. The
  CLI requires one explicit `--data-dir`; its fourteen repository model commands do not use the
  network. Only confirmed `model migrate` can apply a supported schema migration,
  and it first retains a verified repository-owned backup. The other thirteen commands
  remain exact-schema and non-migrating. `pending-operations` reads only bounded durable state and
  returns exact prepared single-file and artifact-set removal generations without
  opening or hashing model bytes. The current product ceilings are 256 GiB per artifact or set member, 4,096
  durable or storage entries, 4,096 set members, 8,192 set-tree entries, 512 GiB of
  aggregate inventory or set-import verification, and
  1 MiB per manifest. Removal is not secure
  erasure and does not affect external copies, caches, backups, or provider records.
  Only local, application-owned storage on the tested platform and filesystem
  configurations is
  within the current boundary; network filesystem semantics and other Windows
  filesystem drivers are not qualified.
- The Ollama adapter is fake-server tested and its read-only preflight has observed
  and verified existing local inventory without generation. The
  separate runtime-only probe consumes one retained caller-supplied stream, accepts
  at most 1 KiB from one `GET /api/version`, requires exact typed version equality,
  and returns non-authoritative version-only evidence. It has no model, inventory,
  generation, connector, retry, reconnect, package, or admission surface. The
  separate attached preflight brackets that HTTP work with point-in-time listener,
  process-incarnation, and executable evidence on Windows and Linux. macOS returns
  unsupported because no admitted public unprivileged listener-owner API exists.
  Linux now selects listener and connection rows through bounded SOCK_DIAG. Its
  holder scan retains the proc root, anchors each process with a pidfd, parses exactly
  one four-field `Uid:` row from each bounded status record for the effective UID, and inspects
  descriptor links relative to the retained process directory. A second anchored
  status read must confirm that the effective UID did not drift. It scans the complete
  admitted descriptor view even after a match. Once a pidfd exists, missing process
  state is accepted as exit only when that pidfd confirms exit. Access denial,
  resource exhaustion, malformed state, and incomplete visibility fail closed.
  That attached report uses independent requests, remains `response_bound: false`
  and `qualified: false`, and creates no runtime identity. The separate
  `--ollama-bound-preflight` command uses one retained direct HTTP/1 connection and
  checks exact reverse established-row attribution before traffic and after every
  fully drained response. Windows evidence is a context-binding PID, not exclusive
  socket ownership. Linux requires exactly one visible same-user descriptor holder,
  but cannot exclude holders hidden by UID, ptrace, proc-mount, PID-namespace, or
  security boundaries. macOS refuses before HTTP because no admitted public
  unprivileged tuple-to-process API is available. The bound report therefore states
  that exclusive socket ownership and application-handler execution are not proven.
  It remains `qualified: false` and creates no runtime, package, qualification,
  activation, or role identity. Executable bytes are not loaded-component closure.
  A separate development-only library preflight now joins a retained runtime-package
  lease, Linux managed launch and isolation, namespace-local process and connection
  evidence, cloud-disable declaration and startup marker, read-only API observation,
  and exact native-load evidence. It reobserves the retained boundaries and closes the
  process tree. Its report remains inert and explicitly leaves application-handler
  proof, exclusive socket ownership, model load or use, effective-runtime identity,
  and qualification false. It has no CLI surface and does not consume the inert
  model-package import. The production cloud-disable allowlist is empty, so its exact
  runtime disposition remains unreviewed. No runtime and model combination is
  qualified.
  The managed target inherits a seccomp socket allowlist installed before launch.
  `socket()` permits only `AF_INET` and `AF_INET6`; every other socket family and
  `io_uring_setup` are denied, and reobservation requires seccomp mode 2.
  An opt-in API returns the unchanged report plus a separate redacted, inert managed
  build binding. That binding constructs only a package-declared typed
  `RuntimeBuildIdentity` after the managed package, process, and native-load join.
  The exact entrypoint is joined to live process and load evidence, but target,
  revision, and other package semantics are not independently live-observed. Cleanup
  is complete and `process_retained_after_return` is false. It explicitly lacks a
  generation-bound provider snapshot, effective output configuration, platform,
  framework, and driver evidence, compute backend and device placement, effective
  context capacity, and a retained live runtime. Effective runtime state, model load
  or use, application-handler execution, and qualification remain false.
  A separate dual-gated one-shot API consumes the static v0.32.15 model binding. It
  requires an opaque admitted-runtime capability produced only from six exact passed
  controls and an independently verified canonical all-pass schema-2 review. It also
  requires a separate opaque generation-path capability that binds the exact package,
  version, source, worker, native record, and frozen external-component set through
  the production generation policy. The capability joins reject cross-operation
  control mixing, alternate frozen-set substitution, caller-authored review status,
  and unreviewed cloud-disable status. Both production allowlists are empty. After
  both independent reviews pass, it keeps the same managed process,
  runtime package lease, native observer, and direct HTTP/1 connection through one
  structured completion and the nine-response residency profile. The model's
  immutable artifact digest and mutable Ollama inventory digest
  are validated as separate identities. Successful redacted evidence records direct
  effective-context observation, equal runtime-reported residency, every connection
  attribution checkpoint, post-generation native load, and final package and
  isolation revalidation. The exact legacy managed-generation evidence schema 1
  remains unchanged. A distinct bracket-observation schema 1 names both retained
  package leases, the private input mapping and input-bound launch digest, the
  separately retained worker, its native closure, and its stable exact private GGUF
  mapping. Both package leases
  are revalidated immediately after generation and again after final observation; the
  model lease is checked again after cleanup. The bounded stable mapping supports
  `model_loaded_proven`, while model use, mapped-page identity and immutability, and
  handler execution remain false. Cleanup still completes before return. The bracket
  constructs and exactly cross-binds generation-bound provider, wire configuration,
  portable platform, actual server and worker closure, normalized worker
  configuration, compute backend, CPU placement, and effective-context observations
  into an inert portable effective runtime state plus a distinct live-attempt join.
  The API does not join the judge receipt, formally prove placement or driver absence,
  prove model weight use or handler execution, establish semantics, or qualify
  anything. It has no CLI surface.
- The grounded path can safely accept only literal-mode token-preserving changes
  under the current evaluator. Open-domain paraphrases and broader modes abstain.
- The typed claim contract and deterministic comparator are implemented. The engine
  can record independently produced comparison evidence on a separate informational
  shadow gate. The application can prepare that evidence from pair extraction and
  attach it to candidate-check or grounded transactions. That gate cannot authorize
  a rewrite or reject a candidate that already passed the hard gates. Literal-token
  failure still abstains. `rewrite-eval --claim-shadow-calibration` runs a
  checked-in fixture corpus through that same candidate-check path and fails if
  shadow evidence changes acceptance. No learned extractor or runtime-backed
  semantic evaluator is connected. The current
  synchronous semantic port is not the future runtime extraction boundary. The raw
  structured-completion port has no semantic authority. The Ollama adapter admits
  only the exact candidate contract currently advertised by discovery. This
  backend-wide admission does not qualify every inventoried artifact for that role.
- CPU-bound product paths remain primarily serial: engine unit and candidate assessment,
  directory inspect walks, and artifact-set member hashing. Bounded worker thread
  concurrency is implemented for `rewrite-eval` deterministic evaluation suite cases
  via `--workers` (clamped 1..=16, defaulting to serial 1, joining by stable index and
  fixture ID to guarantee bit-for-bit reproducibility). The eval and Ollama preflight CLIs
  use a current-thread Tokio runtime because the retained HTTP/1 session has
  `max_concurrency: 1` and no connector pool. Compilation and ordinary tests already use
  host cores; Linux isolation and managed-attestor tests pin to one thread because they
  share process or namespace state. A bounded worker pool for independent file hashing
  remains planned. Concurrency must not parallelize retained inference, managed isolation,
  or exclusive lifecycle work, and it must not oversubscribe cores while a local runtime
  is generating.
- UTF-16, Markdown, DOCX, profiles, profile persistence, document briefs, complete
  multi-document mutation and recovery transactions, API, MCP, Agent Skills, Agent
  Plugins, and native desktop are not implemented yet. Schema-7 artifact, evidence,
  and atomic qualification-preregistration persistence, one-file checked replacement,
  and dry-run directory transaction planning are implemented.
- Positive human-adjudication authority is not implemented and must not use the
  structural V1 policy as a substitute. V1 omits the reviewer-directory trust
  snapshot, signature and key-epoch contract, rubric, outcome subject, tie and pass
  rules, reviewer visibility and assignment rules, adjudication replacement rule,
  and evidence-handling policy. Production human-policy roots remain empty until a
  reviewed V2 contract and explicit governance and retention decisions exist.
- Positive resource-phase derivation is implemented but unavailable in production.
  The inert target-attempt
  result, pidfd-bound Linux worker high-water observation, exact runtime and model
  payload sizes, inseparable provider completion, and Approved-only app measurement
  authority now close the live app boundary. The strict eval runner and receipt join
  consume that authority and compile the exact portable attempt result. Strict
  batch-set and repeatability propagation, the complete Passed closure, and the
  resource-manifest compiler are implemented. Production resource-policy roots remain
  empty, and the final qualification compiler must reload the full attempt closure.
  The strict candidate and judge routes now preserve a supplied original absolute
  deadline through every live boundary and mandatory finalization. The consuming
  Active operation is the sole public high-level candidate and judge entry. It
  supplies Prepared's retained clock and one lifecycle after exact plan-order request
  or repetition-scope validation and prevents judge traffic before candidate
  completion. The process-local subject, two-phase successful settlement, target-only
  attempt-record and completed-receipt collection, one-shot ledger sealing, exact
  receipt-to-record closure, and ledger-before-judge gate are implemented. Active
  also owns structured-response compilation, no-replace
  publication, fresh readback, receipt compilation, and exact settlement. A typed
  postprocessing failure consumes the ordinal, derives the exact failed-attempt
  record, and, when mandatory finalization passes, retains a fresh-revalidatable
  attempt-ledger interruption, skipped later manifests, and noncompleted operation
  receipt. Schema 10 makes the precursor checkpoint and exact completed-or-failed
  candidate closure durable. Completed closure binds app-root publication, canonical
  storage, bounded readback, receipt, and attempt metadata atomically. Bounded
  read-only reconciliation now runs before Prepared activation and allows only an
  entirely pristine plan. It does not retry, repair, promote, delete, or fabricate
  evidence. Schemas 11 through 20 retain the terminal, judge, phase, receipt-set,
  deterministic, repeatability, qualification, invalidation, selection,
  activation decision, and active generation binding
  contracts in the [durable evidence schema history](#durable-evidence-schema-history).
  Their immediate-transaction writers grant no qualification, activation,
  or live-use authority.
  Schema 11 now retains successful target attempt ledgers and complete repeatability
  phase manifests; schema 16 retains Passed repetition results.
  Stored digests or caller-selected measurements cannot substitute for those typed
  observations.
- The model-free evaluator does not assess open-domain paraphrases and must abstain
  on them.
- No public API, schema, package, executable name, or configuration namespace is
  frozen.
- Rewrite records use unkeyed SHA-256 identity digests. These are not anonymization
  and can permit dictionary attacks on short predictable text. Stable local traces
  require an installation-keyed digest decision.
- The README includes one reproducible Linux-first rendering of verbatim output from
  the current release-optimized candidate-check binary. Model-backed rewrite,
  abstention, diff, trace and native desktop screenshots remain gated on their
  complete release-build behaviors under the screenshot policy.
- Evaluation data and user-research policies are proposed, not approved. No
  non-synthetic collection is authorized.
- The versioned hybrid scorecard executes two exact deterministic suites, requires
  their complete corpus and fixed policy digests to match the selected plan, and
  reports exact expectation results and transformation coverage. It normalizes
  blinded, order-swapped structured judge observations only after both suites pass.
  Its serializable report still labels judge observations caller-declared and
  triage-only. A separate typed executor now runs both orders over one already
  preflighted retained Ollama stream and returns a nonserializable receipt binding the
  plan, rubric, observation batch, retained preflight, exact request and response
  digests, and response ordinals. That receipt does not prove managed isolation,
  handler execution, model load or use, candidate generation, effective identity,
  semantics, or qualification. Neither the scorecard nor the receipt can override
  hard gates or replace human release adjudication. The executor has no CLI surface.
  Every retained-session completion rejects UTF-8 input above the absolute 4 MiB
  ceiling before wire serialization or completion traffic.
  A separate opt-in retained-session profile for reviewed Ollama v0.32.15 sends one
  structured completion followed by two exact, equal singleton `/api/ps` observations
  around final version, inventory, and details checks. Its nonserializable receipt
  proves only stable runtime-reported post-generation residency on that transport.
  Runtime memory size is not package inventory size. Handler execution, model use,
  resident-page identity, effective identity, and qualification remain false. This
  profile is joined only by the one-shot managed generation API. It is not joined to
  the local-judge executor.

## Next logical operations

The detailed handoff is in the
[0.2 grounded engine and CLI plan](planning/0.2-grounded-cli.md). The immediate order
is:

An in-memory terminal-evidence planner now derives one operation receipt and binds
a phase interruption only when interruption facts are supplied for a noncompleted
receipt. It does not persist, construct a qualification record,
or acquire live authority. Read-only attempt-ledger rederive rebuilds the
target manifest from schema-10 rows and does not write. Schemas 11 through 20 retain
the terminal, judge, phase, receipt-set,
deterministic, repeatability, qualification, invalidation, selection,
activation decision, and active generation binding
contracts in the [durable evidence schema history](#durable-evidence-schema-history).
Their immediate-transaction writers grant no qualification, activation,
or live-use authority. Schema 11 now retains successful target attempt ledgers and
complete repeatability phase manifests; schema 16 retains Passed repetition results.
Bounded read-only candidate-attempt reconciliation now runs before `Prepared`
activation. It inspects at most the plan's 1,024 attempts in plan order, classifies
each as not started, checkpoint-only, terminal failed, or terminal completed, and
compares durable metadata with the canonical application evidence root. Activation
proceeds only when every attempt is pristine. Checkpoints, published bundles without
terminal metadata, terminal metadata without matching storage, ambiguous terminal
commits, unexpected staging, corruption, or an exceeded bound fail closed without
retry, repair, promotion, deletion, or fabricated evidence. The existing pretraffic
checkpoint remains the concurrency barrier after this read-only admission check.

1. Preserve the schema-10 store, including the durable candidate execution closure,
   the schema-9 portable plan and case foundation,
   all unchanged schema-7 preregistration, and schema-6 lifecycle,
   migration, retained package-object, SOCK_DIAG, isolation, attestation, redaction,
   cancellation, and informational shadow boundaries.
2. Freeze and review one complete source-built Ollama runtime package. The historical
   official v0.32.15 archive review remains blocked because it cannot establish
   source-to-binary lineage or exact external platform component identity. The
   controlled-build contracts, retained Linux executor, static offline source builder,
   two-attempt comparison, sealed helper bootstrap, digest-verified private input
   snapshot, private output publication, and deterministic native fixture now exist.
   A historical frozen closure was built twice and independently reacquired on
   2026-08-26; both complete output trees and their portable ordinary Unix permission
   bits matched. That target-owned evidence was later removed and no longer supplies
   authority. Set-user-ID, set-group-ID, and sticky bits fail the controlled-build
   output boundary. The retained-file private model-root capability is now complete,
   including the helper protocol and live Linux validation. Produce and independently
   reacquire a fresh closure containing that final helper, then
   separately
   adjudicate source lineage, transformation, license, frozen native closure, managed startup,
   and cloud disable from typed retained evidence. Compile an all-pass schema-2 review
   before adding any exact runtime to the cloud-disable production allowlist. This
   does not authorize its generation worker.
3. Retain the completed dual-gated one-shot managed generation bracket. Admit an exact
   runtime and separately review its exact package-and-worker generation path. The
   bracket now observes and joins its generation-bound provider snapshot, complete
   closed configuration, platform and explicit driver class, actual server and worker
   component sets, normalized worker configuration, compute backend, CPU placement,
   and effective context. Managed Linux launch establishes and reobserves a private
   mount namespace, private procfs, reviewed device view, private read-only model
   root, retained worker, native closure, and exact GGUF mapping without exposing host
   paths. The portable effective-state identity excludes installation generations,
   frozen discovery provenance, PIDs, object identities, requests, responses, and
   residency. The separate live join binds those exact attempt facts. Cleanup and
   final revalidation of both runtime and model package leases must succeed before
   completed authority releases the state. After precursor consumption, a failure at
   a trustworthy typed closeout boundary returns an exact portable failed-attempt
   record while retaining its typed primary cause and every cleanup or revalidation
   cause behind redacted debug output. A runner failure before typed closeout or an
   ambiguous terminal commit can instead leave only durable partial state. Execution
   error is reserved for an inability to produce either trustworthy completed
   authority or an exact failed record. CPU-only observations remain bounded evidence,
   not formal placement proof. The completed managed attempt carries exact
   V2 managed evidence, successful cleanup, the retained response, and internally
   parsed candidates. App-owned publication derives candidate bytes from that
   response, publishes the exact evidence tree without replacement, independently
   reacquires it, and reloads every fixed record before deriving an inert completed
   receipt. The eval-owned join consumes that receipt and the nonforgeable completed
   attempt, reopens the bundle, and issues one `VerifiedCandidateBatch`. The
   semantic-order `VerifiedCandidateBatchSet` consumes one freshly revalidated batch
   per suite case and rederives its portable receipt set internally. Neither static
   inventory, a file mapping, nor API residency proves model weight use.
4. Keep attached Windows and Linux evidence as observation-only. Do not use it as a
   fallback for a failed managed launch. Windows exact native-load binding and
   managed isolation remain unsupported; macOS remains unsupported.
5. Preserve the distinct candidate-generation receipt over that same retained runtime
   and model boundary, the frozen selection policy, complete receipt-set closure,
   exact deterministic case contract, retained `VerifiedGenerationCaseMaterial`,
   live-authority batch set, portable deterministic evaluation record, and qualified
   deterministic compiler and offline candidate-to-judge preparation join with its
   exact two-order schedule, request aggregate, compatibility hard-gate projection,
   app-owned managed-judge precursor, exact no-launch pairing of both real runner
   handoffs, crate-private no-launch runner configuration with complete retained
   authority and exact preflight, limits, runtime, isolation,
   launch-plan-to-model-package lease identity, model, and installation-generation
   closure, phase-ordered observer with exact per-attempt request, response,
   residency-receipt, and effective-state sealing, pure
   judge-output normalizer, schedule-wide observation authority with five exact
   evidence aggregates and a dedicated effective-state join, and the schedule-wide
   cleanup-gated app package that rejects final-attempt substitution and retains the
   complete observer authority. Preserve the portable
   schedule-indexed response identity and its exact rederived request association;
   repeated nested provider response IDs must remain distinct presentation records.
   Preserve the implemented single-entry managed schedule executor, eval-owned
   cleanup-gated durable receipt with exact ordinals `8..(7 + 9 * N)`, canonical
   compatibility triage, and opaque join with mandatory full-record revalidation.
   Keep all judge evidence probabilistic and triage-only because these bindings do
   not prove semantics or qualification.
6. Preserve the implemented phase and operation records, compact
   `GenerationQualificationRecordV1`, ordered live-join authority, app assessment
   authorities, deterministic one-at-a-time request builder, streaming projection
   authority, staged Draft -> Projected -> Prepared compiler, the schema-7 atomic
   preregistration cohort, the schema-8 effective-package V2 plus generation-system
   foundation transaction, the schema-9 portable plan and case foundation, and the
   schema-10 candidate checkpoint and terminal closure.
   Preserve rejected pretraffic terminalization, the strict resource
   and human phase-policy verifiers, their typed inert source-denial records, and the
   app-owned denied-phase authorities. Preserve the completed fail-fast pretraffic
   phase-policy refusal so empty production roots cannot cause model traffic.
7. Preserve the eval-owned positive resource runner and receipt join over the
   Approved-only app measurement authority, inert attempt result, exact package
   payload sizes, pidfd-bound worker high-water observation, strict batch-set mode,
   repeatability resource collection, complete Passed closure, and resource-manifest
   compiler and consuming Active operation owner. Preserve Active as the sole strict
   candidate and judge entry with exact plan-order request and repetition scope,
   candidate-before-judge ordering, its Prepared deadline, single lifecycle,
   no-retry terminalization, and mandatory finalization. Preserve the process-local
   Active subject, two-phase completed candidate settlement, target-only record
   collection, exact target completed-receipt retention, one-shot attempt-ledger
   closure, receipt-to-record validation, ledger-before-judge gate, Active-owned
   postprocessing failure closure, and exact in-memory interruption evidence. Preserve
   foundation-gated preregistration with its retained recursively checked readback,
   newly inserted precursor checkpoint, Active-owned pending completion, app-root-bound
   publication and reacquisition, and atomic completed-or-failed terminal persistence.
   Bounded activation reconciliation now runs before Prepared activation and allows
   only an entirely pristine plan. It does not retry, repair, promote, delete, or
   fabricate evidence. An in-memory planner now derives that receipt and binds a
   phase interruption only
   when interruption facts are supplied for a noncompleted receipt. It does not
   persist, construct a qualification record, or acquire live
   authority. Read-only attempt-ledger rederive rebuilds the target manifest from
   schema-10 rows and does not write. Schemas 11 through 20 retain the terminal,
   judge, phase, receipt-set,
   deterministic, repeatability, qualification, invalidation, selection,
   activation decision, and active generation binding
   contracts in the [durable evidence schema history](#durable-evidence-schema-history).
   Their immediate-transaction writers grant no qualification, activation,
   or live-use authority.
   Schema 11 now retains successful target attempt ledgers and complete repeatability
   phase manifests; schema 16 retains Passed repetition results.
   A positive human authority requires a reviewed V2
   policy and explicit reviewer-governance and evidence-retention decisions. The eval-owned
   `VerifiedGenerationQualification` compiler is implemented from fresh durable readbacks
   and every required live authority. Next,
   project the 74 deterministic and 120 editorial development cases into
   preregistered smoke, calibration, and locked manifests. Deterministic gates remain
   the only machine acceptance authority, and human adjudication remains the release
   authority.
8. Finish remaining CLI recovery and packaging evidence, then capture model-backed
   screenshots only from the complete passing release path.

Later work follows the dependency order in the
[phase execution plan index](planning/README.md).
