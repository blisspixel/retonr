# Development snapshot

This is a development snapshot for hands-on testing. It is **not** a milestone
release under the version policy in
[the roadmap](https://github.com/blisspixel/retonr/blob/main/docs/roadmap.md).
Milestone 0.2 is still in progress, and no milestone has been released.

## Changes in this snapshot

- Extends model-free `retonr check` abstention reporting, touch-up fidelity, and
  editorial lint without changing model or runtime qualification status:
  - `retonr check` abstaining with `semantic_uncertain` now locates all differing
    word changes (substitution, missing, added, and strict identical-run `moved`)
    through bounded Myers token alignment, displaying up to 32 span failures with
    exact overflow totals and truncation disclosure instead of stopping at the first
    mismatch.
  - `RewriteMode::Literal` (`touch-up`) enforces punctuation and identifier-case
    fidelity invariants, rejecting clause-boundary moves, polarity-comma flips, mood
    flips, restrictive-comma flips, quotation-boundary shifts, and case-sensitive
    identifier casing changes while preserving legitimate punctuation and
    capitalization fixes. `rewrite-eval --meaning-check` reports the `literal_arm`
    results alongside non-literal checks.
  - Comparative `retonr lint source.txt --candidate candidate.txt` matches
    findings using 24-byte context windows and adjacent word tokens so removing an
    earlier occurrence keeps accurate retained locations. `EditorialFinding` adds
    optional deterministic `ProposedAction` proposals across 16 rule families while
    keeping structurally ambiguous families `review`-only.
  - `retonr lint --fix-dry-run [-o PATH]` applies non-overlapping automated actions
    in bounded passes (max 10 passes), verifies newline/protected-value fidelity and
    zero newly introduced findings after each edit, and writes `-o PATH` only when
    `retonr check` accepts the resulting candidate.
  - `excessive_dash_density` skips unspaced numeric en-dash ranges between ASCII
    digits, `transition_pileup` and `summary_pileup` normalize against 1,000-word
    density, and `rewrite-eval` adds offline SHA-256-verified `--lint-controls` and
    `--lint-writing-samples` firing-rate measurement with content-free JSON output.
  - Hardens DoS, TOCTOU, and fidelity edge cases: linearizes URL closer trimming,
    tautology scanning, `strip_leading_that`, `FindingCollector` overlap checks,
    `repeated_conclusions`, `lint_fix_dry_run` overlap detection, and CLI/TUI line
    wrapping; caps candidate ranking lint at 16,384 findings; fixes repeated
    hyphenated `non-refundable` polarity counting and touch-up quote-merge/boundary
    checks; enforces direct non-symlink retained reads in `model device-evidence` and
    `lint-controls`; rejects bidi/control metadata in `lint-controls`; fixes
    `retonr lint --fix-dry-run` error commands and `-o -` stream isolation; and
    prints `meaning_invariant: <code>` lines on `semantic_mismatch` text reports.
- Hardens the model-free CLI, engine, text adapter, and TUI:
  `retonr lint --list-rules` lists all 47 editorial lint rule families offline
  and `retonr links rules` lists all 22 reviewed link-cleanup rules and 4
  signed-URL skip indicators (text or JSON). Fixes UTF-8 BOM and lone-CR
  line/column parity across `lint`, `links clean`, `check`, and `tui`; rejects
  candidate BOM injection on BOM-less sources; fixes balanced parentheses in
  URL extraction and trailing-slash `--path-prefix` matching; eliminates
  quadratic scanning in `inspect --locate`, `links`, and folded editorial
  residue lint; bounds single-document `lint` and style-sample measurement
  memory and escapes Unicode bidi/invisible controls in CLI parse errors and
  diagnostics; enforces exact zero-change refusal on `--max-change-pct 0`;
  treats symlinked `.c2pa` and `.xmp` sidecars as incomplete scans; blocks
  intermediate symlink and non-directory ancestor collisions under directory
  `rewrite --dry-run --output-dir`; rejects `--trace -` and
  `--format json -o - --diff` on `check` and `rewrite`; improves `check`
  structure failure reporting, stdin collision guards, directory
  `edit_level_requested` text output, `doctor` active artifact id text output,
  and existing-path diagnostics; hardens Windows reparse-point handle checks;
  and adds `-r`, `[wrap/sync]` status, document-ordered located findings,
  per-pane span highlights, scroll clamping, retained scroll/highlights across
  failed reloads, and scrollable help to `retonr tui`.
- Bundled SQLite moves to the rusqlite 0.43.0 release, which includes the
  libsqlite3-sys fix for RUSTSEC-2026-0459. cap-primitives 4.0.3 clears
  RUSTSEC-2026-0482, rustix 1.1.6 clears RUSTSEC-2026-0486, and url 2.5.9 clears
  `RUSTSEC-2026-0592`, and `serde_json` 1.0.157 clears `RUSTSEC-2026-0649` and
  `RUSTSEC-2026-0650`. The Rust toolchain pin is 1.100.1. sha2 is 0.11.3 and
  clap_mangen is 0.3.4. pin-project-lite is 0.2.19; 0.2.17 was yanked
  because it could accept syntax that bypasses the pin drop guarantee.
  flate2 is 1.1.11, toml is 1.1.6, and winsafe is 0.0.29.
  Documentation checks install Node.js 26.14.0. Retained Linux
  execution calls `syscall(SYS_execveat)` because rustix 1.1.6 no longer
  exposes `runtime::execveat`, and musl has no `libc::execveat` wrapper.
- `retonr lint` matches the collocation `delves into` and a sentence-final
  `Let's dive in` or `lets dive in`. Past-tense `delved into`, a bare `dive into`,
  and `dive in` followed by another word stay unmatched. A quoted phrase stays
  unmatched. Lint still makes no authorship or detector claim.
- `retonr lint` scores the eight model-impression families and the ten
  assistant-residue families that were already annotated. The new families
  include sycophantic affirmation, a first-person capability disclaimer,
  packaged takeaways, empty both-sides framing, a knowledge-cutoff disclaimer,
  leftover `[Company]` and `[value]` placeholders together, and an empty
  one-size-fits-all close. A quoted phrase stays unmatched. Lint still
  makes no authorship or detector claim.
- `retonr lint` scores eight prose families that were already annotated:
  `due to the fact that` and `at this point in time`, the stack
  `may possibly suggest`, `is a term used to describe`,
  `in this section we will explore`, a label that restates itself
  (`Scalability: the system is scalable.`), `everyone knows that`, a pileup
  of canned disclaimers, and three anaphoric openers such as `This means`.
  One canned disclaimer stays quiet. Two anaphoric openers stay quiet.
  A quoted phrase stays unmatched. Twelve structural families stay annotated,
  including nominalization, noun stacks, and bare words such as `Recently`.
  Lint still makes no authorship or detector claim.
- `retonr lint` matches the negative-parallel formula `it's not a cache, it's`
  and `not just a tool, it's`, plus the stock phrases `a testament to` and
  `plays a crucial role` or `plays a pivotal role`. `It is not ready, it is late`,
  `it is not 12, it is 14`, `plays a role`, and `last will and testament` stay
  unmatched. A quoted phrase stays unmatched. Lint still makes no authorship
  or detector claim.
- `retonr lint` matches `You're absolutely right` and `If you'd like, I can also`,
  including a curly apostrophe, along with the uncontracted phrases. A
  sentence-start `On the one hand` matches with `On one hand`. `You are right
  that`, `I can also attach`, and a quoted phrase stay unmatched. Lint still
  makes no authorship or detector claim.
- `retonr lint` matches scene-setting openers `in the ever-evolving landscape`,
  `in an increasingly digital world`, `in this day and age`, and
  `as we navigate the complexities`. It also matches `plays a critical role`.
  `The ever-evolving requirements list`, a bare landscape, and a quoted phrase
  stay unmatched. Lint still makes no authorship or detector claim.
- `retonr lint` matches a comma-led `highlighting the importance`,
  `underscoring the importance`, or `reflecting a broader` as empty significance.
  `, improving performance` and `is highlighting the importance` stay unmatched.
  Lint still makes no authorship or detector claim.
- `retonr lint` matches `the future is bright` and `only time will tell` as a
  generic close. The longer corpus sentence keeps its original evidence. A
  quoted slogan, `the sky over the field is bright`, and `only the time will
  tell` stay unmatched. `having said that` and `with that being said` match as
  canned transitions. `it is worth mentioning that` and `it's worth mentioning
  that` match as throat-clearing, including a curly apostrophe. `It is worth
  mentioning the cache size` stays unmatched. Lint still makes no authorship
  or detector claim.
- `retonr lint` matches `unlock the power of` as puffery. The journey sentence
  keeps its original collaboration evidence and also reports that shorter
  phrase. `Unlock the power supply` stays unmatched. `experts agree that` and
  `it is widely believed that` match as vague attribution. `The experts agree
  on the date` stays unmatched. `each and every` and `first and foremost`
  match as redundant qualifiers. `needless to say` and `it goes without
  saying` match as throat-clearing. `for all intents and purposes` matches as
  circumlocution. `in the event that` and `in order to` stay unmatched. Lint
  still makes no authorship or detector claim.
- `retonr lint` matches `be that as it may` as a canned transition and
  `it bears mentioning that` as throat-clearing. `in spite of the fact that`
  and `until such time as` match as circumlocution. `Be that as it was`,
  `it bears mentioning the cache size`, `in spite of the delay`, `until such
  time`, and a quoted `until such time as` stay unmatched. Lint still makes
  no authorship or detector claim.
- `retonr lint` matches `in light of the fact that` and `at the present time`
  as circumlocution. `in light of the delay`, `at the present`, and a quoted
  `in light of the fact that` stay unmatched. Lint still makes no authorship
  or detector claim.
- `retonr rewrite --clipboard` and `retonr rewrite --copy-output` exit 3 with
  reason `clipboard_unavailable` before any file or clipboard access. The
  command does not read or write the clipboard. Paste and copy-back stay
  unavailable until wave 10 qualifies a local model. `retonr rewrite` without
  a source or either flag remains a usage error.
- A non-UTF-8 `lint` or `check` input exits 1 as an operational
  `input_unreadable` error. The text names the path and whether it was the
  source, candidate, or writing sample, and says to save the file as UTF-8 or
  run `retonr inspect`. JSON includes `input_role` and `diagnostic`.
- A `semantic_uncertain` abstention includes `semantic_note`. Touch-up accepts
  punctuation and capitalization only. Removing or replacing a word, including a
  lint-flagged residue span, stays an abstention until a wider edit level is
  enforced. The note does not echo the changed words. Receipt schema 2 carries
  the same note. Schema 1 had no semantic note.
- `retonr lint` findings include the family id and a phrase span. Text output
  prints `line N col M` and escapes the evidence. Single-sentence families also
  match bounded variants. Dashes (em dash, en dash, and ` -- `), a bounded emoji
  set, stacked tricolons, and "not just/merely/only" formulas use a
  short-document floor and a per-1,000-word rate. Emoji matching is that block
  list, not the Unicode emoji property. An independent held-out set covers every
  catalog family. Lint still makes no authorship or detector claim.
- `retonr --help` states that Retonr is a local-first copy editor. It makes small,
  checked copy edits toward the writer's own style. It adds no watermark, tracking,
  or attribution, and it makes no claim about detectors, authorship, or disclosure.
- `retonr inspect` counts tag characters separately from other format marks.
  The inspect result schema is 3. `--locate` reports line, column, and escaped
  code points for invisible runs. `--decode-tags` is off unless requested and
  prints an escaped ASCII mapping, marked as data rather than an instruction.
  `possible` on the unstructured text carrier is a byte shape, not a validated
  credential. `http_links` counts protected http(s) URLs and names listed query
  parameters. It does not fetch those URLs and does not print them. Every
  inspect report includes the provenance notice. The notice states that Retonr
  cannot detect statistical watermarks in word choice, and that a light-touch
  edit is not a provider-mark removal operation.
- `retonr check` rejects a candidate that adds or lengthens a retained invisible
  run the source did not already contain. That includes tag characters, variation
  selectors, the Mongolian vowel separator, and the other inventoried format marks
  that are not already hard-unsafe. Deleting such a run is still allowed. A source
  that already contains a hard control, bidi mark, or zero-width joiner must stay
  byte-identical.
- A `semantic_uncertain` abstention names the first changed literal token as
  `line N col M: word_changed altered` (or `missing` or `added`) and does not echo
  the token. `--diff` still compares the source with the accepted output, so an
  abstention remains `diff: unchanged`.
- JSON errors for an unreadable check or lint input include `input_role`. Policy
  refusals for a missing qualified artifact, overlapping directory roots, and an
  output directory that collides with the source include a stable `reason`.
- A changed quantity now abstains with `protected_value_changed`. A dropped or
  flipped sign, a unicode minus, a dropped currency sign, a removed fraction
  slash, and a flipped comparison are protected. Decimal points, percent signs,
  range hyphens, and collapsed fractions still abstain. Unrelated punctuation
  is not a protected quantity. The report names `line N col M: kind change`
  and does not echo the protected text.
- `retonr model device-evidence` accepts a fitr export whose need state is
  `INCONCLUSIVE`. Malformed evidence, an unknown state, and a dishonest
  disclaimer still fail.
- `retonr check --edit-level` reports `semantic_evaluator:
  literal-token-sequence-v1` and `edit_level_effective: touch-up`. A wider
  requested level notes that only punctuation and capitalization are accepted.
- The same check report includes `changed_token_pct` and `changed_char_pct`.
  Those percentages compare word occurrences. Whitespace is only a separator,
  and a pure reordering measures as no change. `--max-change-pct N` abstains
  with `change_budget_exceeded` when either rounded percentage is greater than
  N, and `--max-change-pct 0` abstains on any edit even when rounded shares are
  0. Without the flag, the share is reported and does not abstain.
  `--style-sample PATH` reports `style_distance`. That distance is not an
  authorship verdict, and it does not accept or rank a candidate.
- A text check leads with a verdict, wraps to the terminal, and ends with a
  one-line fidelity receipt. Usage errors name the bad argument, print a usage
  line, and point at help. The read-only TUI status uses the same verdict word
  and the first located span. JSON keeps the versioned record.
- `retonr check --receipt PATH` writes receipt schema 2 only when asked. The
  file nests the rewrite record at schema 2 and adds the tool version, commit,
  UTC time, effective edit level, the two change percentages, and
  `semantic_note` when the check abstains on a wording change. Its notice
  says: "The report is evidence of Retonr's process. It is not an authorship
  certificate, legal opinion, publisher approval, or proof of compliance." The
  file contains no source text. Omitting the flag writes no receipt.
  `--dry-run` still writes the receipt and does not write the document. A
  directory check refuses the flag.
- `retonr links clean` writes a new copy, or only a report with `--dry-run`.
  The default removes the exact pair `utm_source=chatgpt.com`. `--campaign`,
  `--tracking`, `--source-chatgpt`, and `--sz-32` add separate families. A
  supported signature query is left unchanged and reported as `signed_query`,
  without the URL or the query value. Reports do not contain full URLs or
  query values. Check still abstains with `protected_value_changed` when a
  candidate edits a URL. The cleanup result schema is 1.
- `retonr rewrite` without a selected qualified local artifact exits 3 as
  `policy_refusal` and does not start a runtime. Identical accepted text is
  `unchanged_identical`. `--version` includes the commit and snapshot.
- `retonr lint` on an unreadable source or candidate now attaches a diagnostic
  naming the path and reports whether the source or candidate failed to read,
  matching `retonr check`.
- Managed Linux process observation tests use deterministic descriptor duplication
  when verifying closed diagnostics rejection, eliminating test race conditions
  during parallel test execution.
- Adds an experimental read-only terminal workbench: `retonr tui SOURCE`, with
  optional `--candidate FILE` and repeated `--protect TERM`. The three panes show
  findings, source, and candidate. `--plain` provides bounded text or JSON previews
  for redirected output and accessible terminals. Validation uses complete inputs;
  previews are truncated and escaped for safe display.
- Serializes terminal rendering with panic cleanup so a background panic cannot
  let a later frame hide the restored cursor.
- Regenerates private bootstrap source archives within the frozen 4,096 descriptor
  limit, with canonical readback and mutation checks. Public mutable-input
  normalization retains its existing held-file contract.
- Includes complete third-party license and notice materials for each platform's
  locked default shipping dependencies and the Rust standard library.
- Adds bounded recursive directory lint and read-only paired-directory candidate
  checks, with explicit inventory limits and per-file findings.
- Hardens retained-file reads against special files, ancestry replacement, and
  concurrent changes, and rechecks staged bytes before publication.
- Fixes controlled bootstrap assembly for the pinned Rust distribution archives:
  installer metadata stays separate while validated manifest-declared payloads
  merge into the toolchain. The actual archives pass the production extractor.
- Adds durable Active receipt, deterministic evaluation, and managed judge-cohort
  persistence. Adds cleanup-gated runtime observations, exact-source evidence
  assembly and publication, and an inert all-pass admission review compiler.
  These internal bridges do not admit a production runtime or qualify a model.
- Adds optional layout bounds on `retonr check`: an edit level, a character budget,
  and an expansion ceiling. These gates decide acceptance before a candidate is
  written. They do not qualify a model.
- Adds `retonr lint` for single-document or comparative inspection of conversational
  residue, cliches, and synthetic patterns. Findings do not create release
  qualification evidence.
- Reconciles stored candidate attempts before Prepared activation. Only an entirely
  pristine plan may activate. The check does not repair, delete, or fabricate
  evidence.
- Persists the local generation-qualification store through schema 20. The store
  writes terminal evidence, one judge-execution cohort, one phase-policy denial,
  one resource-attempt result, one receipt set, one deterministic evaluation, one
  repeatability terminal result, one qualification record, one invalidation, one
  selection, and atomic generation activation or deactivation transitions over
  the single-slot active binding table. Each write is its own immediate
  transaction. A stored row grants no launch, runtime, or live-use authority.
- Adds terminal generation qualification closeout for Passed and PolicyDenied
  outcomes, compiles the eval-owned `VerifiedGenerationQualification` and
  `VerifiedGenerationActivation` authorities from fresh durable readbacks and
  live authorities, and adds deterministic zero-network protocol plan projection
  for the Stage 1 smoke suite and checked-in synthetic editorial corpora.
- Updates current-state, planning, roadmap, and readme documentation.
  No model and runtime combination is qualified, and no launch or live-use
  authority is granted.

## What these artifacts are

- Unsigned and unnotarized. There is no code signature, no notarization, no
  build attestation, and no software bill of materials.
- Not the documented distribution path. The planned bootstrap installers
  described in
  [Installation and distribution](https://github.com/blisspixel/retonr/blob/main/docs/distribution.md)
  are not published, and nothing here should be treated as an installer.
- Not a stable channel. No published pointer resolves to this tag.
- Built and smoke-tested on the three targets listed below. **This is not a
  support claim.** The Windows and Linux Arm64 rows and the macOS Intel slice in
  the release target matrix have no evidence here.
- The Linux archive also contains `retonr-isolation`, an internal
  managed-runtime helper. It is packaged for exact-byte review and is not a
  standalone user command or evidence that model-backed rewrite is available.

Verify the SHA-256 digest of any asset you download against the list below
before running it.

## Built targets

| Target | Runner |
| --- | --- |
| `x86_64-unknown-linux-gnu` | `ubuntu-latest` |
| `aarch64-apple-darwin` | `macos-latest` |
| `x86_64-pc-windows-msvc` | `windows-latest` |

## What the binary does today

`retonr check` validates a complete candidate rewrite against a source document
without using a model. It reports whether the candidate preserved protected
values, structure, and literal token content, and it can write the accepted
bytes, or the exact original after an abstention, to a new file. A changed
quantity abstains. Optional edit level, character budget, and expansion ceiling
flags enforce layout bounds. An optional change-share ceiling can abstain.
`--receipt` writes a separate local receipt only when asked. `retonr links clean`
copies a document and removes a documented referral parameter only when asked.

`retonr lint` inspects one document, or compares it with a candidate, for
conversational residue, cliches, and synthetic patterns. `retonr rewrite` runs
the current model-free rewrite transaction and exits 3, without starting a
runtime, when no qualified local artifact is selected. `retonr inspect` performs pre-model
source inventory. `retonr model` administers exact local model artifacts offline.
These commands do not download, qualify, activate, or run a model.

`retonr tui` presents existing candidate validation and editorial lint in a
read-only terminal view. Interactive mode requires terminal input and output;
use `--plain` for redirected output. It does not generate or write documents.

Model-backed rewrite, managed runtime execution, profiles, agents, and the desktop
application are not exposed by this binary. See
[Current state](https://github.com/blisspixel/retonr/blob/main/docs/current-state.md),
which is the only authority for implemented behavior.

## Known limits

- Single-file `check`, `rewrite`, and `tui` accept only UTF-8 plain-text documents
  up to 16 MiB each. TUI accepts regular files and refuses stdin and directories.
- Recursive lint and paired-directory checks are read-only, bounded operations;
  they do not provide multi-document mutation or recovery transactions.
- The candidate must be a complete replacement document, not a patch.
- The current evaluator accepts punctuation and capitalization at touch-up.
  A changed quantity abstains. Open-domain paraphrases abstain by design.
- No public API, schema, package, executable name, or configuration namespace
  is frozen. Any of them may change without a migration in `0.x`.
- Unkeyed content digests in reports are identifiers, not anonymization.

## What this software does not claim

Retonr does not erase upstream provider records, prove human authorship, defeat
any classifier or detector, or satisfy an external disclosure obligation. A
light-touch edit is not designed to, and is not claimed to, remove a provider
mark, and Retonr does not test for one.

## Reporting

Read
[the snapshot testing guide](https://github.com/blisspixel/retonr/blob/main/docs/testing-snapshot.md)
before filing anything. For a suspected security issue, follow
[SECURITY.md](https://github.com/blisspixel/retonr/blob/main/SECURITY.md) and use
private vulnerability reporting rather than a public issue. No tagged version is
supported for production use.
