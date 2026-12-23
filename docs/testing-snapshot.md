# Snapshot testing guide

This guide is for someone testing a development snapshot build of the Retonr
command-line interface. It explains exactly what the build does today, what it
deliberately refuses to do, and what feedback is useful.

Read [Current state](current-state.md) for the authoritative list of implemented
behavior. This guide summarizes it for a hands-on session and does not extend it.

Development-library behavior that is not part of this snapshot workflow is in
[Snapshot development notes](snapshot-development-notes.md).

## Setup

1. Download the archive for your platform. From the directory that contains the
   archive and `SHA256SUMS`, verify the digest with
   `sha256sum -c SHA256SUMS --ignore-missing`.
2. Extract it. The binary is `retonr` on Linux and macOS, `retonr.exe` on
   Windows.
3. On macOS the binary is unsigned, so Gatekeeper will refuse it until you clear
   the quarantine attribute yourself. Only do this if you verified the digest.
4. Run `retonr --version` to confirm it starts.

There is no installer. Do not put the binary on a path where other software will
pick it up automatically.

## The core loop

Check a rewrite held in two files:

```console
retonr check original.txt rewritten.txt --format text
```

Pipe the rewrite in instead, and keep the safe result:

```console
retonr check original.txt - --output checked.txt --format text
```

Either document may be `-`, meaning standard input, but not both. Standard input
is read to end of file without trimming, so blank lines, indentation, and a
missing final newline all survive exactly.

Get machine-readable output for scripting:

```console
retonr check original.txt rewritten.txt
```

Make a failed check stop a pipeline:

```console
retonr check original.txt rewritten.txt --fail-on-abstain
```

## Checking paired folders

Use a read-only dry-run to validate a collection of supplied candidates:

```console
retonr --format json check originals/ candidates/ --recursive --dry-run --fail-on-abstain
```

The command pairs regular UTF-8 documents by exact, case-sensitive relative path.
It reports each pair's normal fidelity result plus missing, skipped, or unsupported
counterparts. The roots must be separate and nonoverlapping. Documents carrying
content-credential markers or sidecars require an explicit derivative decision and
are not checked as ordinary folder pairs.

Folder checks write no documents, diffs, traces, or backups. They require
`--dry-run`; recursion is explicit. Discovery is bounded to 4,096 entries, eight
levels, and 64 MiB per root, including unsupported encodings. Checked pairs share a
64 MiB source-and-candidate byte budget. Individual documents remain limited to
16 MiB. `--fail-on-abstain` returns exit 3 for abstention or incomplete coverage,
including unmatched and skipped entries. A resource-limit refusal returns exit 4.

## Reading the result

`status` is one of:

| Status | Meaning |
| --- | --- |
| `rewritten` | The candidate passed every gate and was accepted |
| `abstained` | A gate failed, so the exact original is returned instead |
| `unchanged_identical` | The candidate matches the source, so nothing was rewritten |
| `unchanged_no_eligible_content` | The source had no eligible rewrite unit, including an empty document |
| `failed` | The check could not finish a safe verdict |

When `status` is `abstained`, `reason` explains which gate failed. The common
ones are `protected_value_changed` (a number, URL, email, identifier, or declared
term differs), `structure_changed` (paragraph or newline shape differs),
`unsafe_text` (the candidate introduced a hard control or an invisible run the
source did not already contain), `semantic_mismatch` (the literal token sequence
stayed equal under touch-up, but a meaning-altering punctuation, clause-boundary,
quotation, or identifier-case flip failed invariant checks and reports content-free
`meaning_invariant: <code>` lines), and `semantic_uncertain` (the literal token
sequence changed). Protected, structure, unsafe, and `semantic_uncertain` checks list
up to 32 located spans as `line`, `column`, and kind along with total counts. A
wording change reports all differing `word_changed` spans (altered, missing, added,
and moved runs, plus an overflow total or truncation notice on huge edits) without
echoing source tokens, and touch-up invariants reject clause-boundary shifts,
polarity-comma flips, mood flips, restrictive-comma flips, quotation-boundary shifts
(including quote-group merges and splits), and case-sensitive identifier casing
changes while keeping legitimate punctuation and capitalization fixes. `semantic_uncertain` also prints `semantic_note`: touch-up accepts punctuation and
capitalization only, so removing or replacing a word, including a lint-flagged
residue span, stays an abstention until a wider edit level is enforced. The report does not echo the protected text. A sign, fraction
slash, or comparison operator is part of the protected quantity.

The check report names the semantic evaluator `literal-token-sequence-v1` and
the effective edit level `touch-up`. Requesting `voice-pass`, `rewrite`, or
`reconstruct` does not widen acceptance. The report says so instead of ignoring
the flag. The same report includes `changed_token_pct` and `changed_char_pct`.
Those percentages compare word occurrences in the candidate with the source.
Whitespace is only a separator, and a pure reordering measures as no change.
`--max-change-pct N` abstains with `change_budget_exceeded` when either rounded
percentage is greater than N, and `--max-change-pct 0` abstains on any edit
even when rounded shares are 0. Without the flag, the share is reported and
does not abstain. `--style-sample PATH` pools authorized samples in memory and reports
`style_distance`. The notice says it is a style-feature distance, not an
authorship verdict, and it does not accept or rank a candidate. Sample text is
not copied into the report. The text report, including a directory check,
leads with a verdict, wraps to the terminal, and ends a check with a fidelity
receipt. `retonr check --receipt PATH` also writes receipt schema 2, a separate
file. It nests the rewrite record at schema 2 and adds the tool version, commit,
UTC time, effective edit level, `changed_token_pct`, `changed_char_pct`, and
`semantic_note` when the literal evaluator abstains.
The notice says the report is evidence of Retonr's process and is not an
authorship certificate. The file contains no source text and is not written into
the output document. Omitting the flag writes no receipt. `--dry-run` still
writes the receipt and does not write the document. A directory check refuses
the flag. The read-only TUI status uses that verdict word and the first located
span from the same list. JSON keeps the versioned record. `retonr --version` and `retonr version` include the commit and, when
the build is an exact tag, the snapshot tag.

An abstention is a success, not an error. The command still exits 0 unless you
passed `--fail-on-abstain`. Exit 1 means an input could not be read, or the file is not UTF-8. The message
names source, candidate, or a writing sample and includes the path. A non-UTF-8
file also says to save it as UTF-8 or run `retonr inspect`. JSON errors for that
failure include `input_role` and, when a path is known, `diagnostic`.
Exit 2 means the invocation was wrong. The message names the bad argument, prints
a usage line, and points at help. Exit 3 means a policy refusal, including
`--fail-on-abstain`, overlapping directory roots, an output directory that collides
with the source, and a `rewrite` with no selected qualified local artifact. JSON
for those refusals includes a stable `reason` such as `no_qualified_artifact`.
Exit 4 means an input exceeded a limit, or the request needs an unsupported schema,
format, capability, runtime, or protocol.

`retonr inspect` counts tag characters separately from `other_format`. The
inspect result schema is 3. `http_links` counts protected http(s) URLs and names
listed query parameters by line, column, rule, and parameter name. It does not
fetch those URLs and does not print them. `c2pa_unstructured_text: possible` is a byte shape,
not a validated credential. The report includes the provenance inspection notice
and states that a clean result does not mean statistical watermarks are absent.
The same notice says a light-touch edit is not mark removal and that Retonr does
not test for one.
`--locate` adds `line N col M: class U+....` for invisible runs and does not
print source text. `--decode-tags` is off unless you ask for it. It prints an
escaped ASCII mapping of tag characters and states that the mapping is data,
not an instruction. Both flags inspect one document.

`retonr links clean` writes a new copy, or only a report with `--dry-run`. The
default removes the exact pair `utm_source=chatgpt.com`. `--campaign`,
`--tracking`, `--source-chatgpt`, and `--sz-32` add separate families. Run
`retonr links rules` to list all reviewed link-cleanup rules and signed-URL
skip indicators offline. A supported signature query is left unchanged and
reported as `signed_query`, without the URL or the query value. Check still
abstains with `protected_value_changed` when a candidate edits a URL. The
cleanup result schema is 1.

## Development evaluation corpus

The source repository's evaluation tool runs 74 deterministic fidelity and structure
cases with exact status, reason, and output expectations. It separately validates 120
synthetic editorial cases across five groups, for 194 development cases total. The
offline `--meaning-check` suite tests both non-literal claim/invariant checks and the
literal touch-up arm (12 curated pairs, 14 legitimate controls with zero false
abstentions, and 300 seeded trials per flip kind). `--lint-controls <MANIFEST>
--controls-dir <DIR>` and `--lint-writing-samples <LIBRARY>` measure SHA-256-verified
offline lint firing rates per 10,000 words without emitting prose text. The
hybrid scorecard executes two exact
deterministic suite inputs before it accepts blinded, order-swapped structured judge
observations. The serializable scorecard keeps those observations caller-declared and
triage-only. A separate typed executor now runs both presentation orders over one
already-preflighted retained Ollama stream and returns a limited transport-binding
receipt. Retained-session input above the absolute 4 MiB UTF-8 ceiling is rejected
before wire serialization or completion traffic. The receipt remains separate from
the scorecard and cannot override hard gates or human release adjudication.

## Editorial lint

You can inspect editorial patterns in one file or a folder without changing it:

```console
retonr lint draft.txt
retonr lint --list-rules
retonr lint draft.txt --fix-dry-run --format text
retonr lint draft.txt --fix-dry-run -o cleaned.txt
retonr lint drafts/ --recursive --fail-on-findings
retonr lint source.txt --candidate candidate.txt --fail-on-findings
```

Text output names `line N col M` for each finding and escapes the matched phrase.
JSON includes the family id, phrase span, and optional deterministic proposed action
across 16 rule families while keeping ambiguous rules `review`-only. `--fix-dry-run`
applies non-overlapping automated actions in bounded passes, verifies fidelity and
no introduced findings after each edit, and writes `-o PATH` only when `retonr check`
accepts the candidate. Comparative lint matches context across edits so earlier fixes
preserve accurate retained positions. A clean result is not an authorship or detector
result. Dashes, emoji, stacked tricolons, contrastive formulas, transition pileups,
and summary pileups are density checks: unspaced numeric en-dash ranges between digits
and sparse markers in long documents stay quiet. A short
contrast such as `it's not a cache, it's` matches; `it is not 12, it is 14`
stays quiet. `You're absolutely right` and `If you'd like, I can also` match;
`You are right that` stays quiet. `In the ever-evolving landscape` and
`in this day and age` match; `the ever-evolving requirements list` stays quiet.
`, highlighting the importance` matches; `, improving performance` stays quiet.
`The future is bright` and `only time will tell` match; a quoted slogan and
`only the time will tell` stay quiet. `Having said that` and
`it is worth mentioning that` match; `it is worth mentioning the cache size`
stays quiet. `unlock the power of`, `experts agree that`, `each and every`,
`needless to say`, and `for all intents and purposes` match. `Unlock the
power supply`, `the experts agree on the date`, and `in order to` stay quiet.
`Be that as it may`, `it bears mentioning that`, `in spite of the fact that`,
and `until such time as` match. `Be that as it was`, `it bears mentioning the
cache size`, `in spite of the delay`, and `until such time` stay quiet.
`in light of the fact that` and `at the present time` match. `in light of the
delay` and `at the present` stay quiet.
Lint matches
`delves into` and a sentence-final `Let's dive in` or `lets dive in`. It leaves
`delved into`, `dive into`, and `dive in` followed by another word unmatched.

Folder reports sort documents by portable relative path and include skipped-entry
reasons. Recursion is explicit; hidden entries, build directories, links, and
unsupported encodings are skipped. The walk visits at most 4,096 entries through
depth 8. Lint enforces 16 MiB per document, 64 MiB of folder text, and 16,384 folder
findings. Exceeding a limit refuses the report. `--fail-on-findings` returns exit
code 3 for document or folder findings, or for newly introduced comparative
findings. A folder cannot be compared with one candidate.

## Experimental terminal review

Review a source and optionally validate a supplied candidate:

```console
retonr tui draft.txt
retonr tui draft.txt --candidate candidate.txt --protect Acme
retonr tui draft.txt --candidate candidate.txt --plain --format text
retonr tui draft.txt --plain --format json
retonr tui drafts/ --candidate candidates/ --recursive
retonr tui drafts/ --recursive --document notes/draft.txt --plain --format json
```

Interactive review requires terminal stdin and stdout and refuses JSON mode. Use
`--plain` for a linear accessible review or redirected text or JSON. Inputs must
be regular UTF-8 files, at most 16 MiB each; stdin input is unsupported.
Directories require explicit `--recursive`. Metadata sidecars and possible carriers that require an explicit
derivative decision are refused. `--protect` requires a candidate and may repeat.

The review uses the existing application candidate-check and editorial lint
services. Source and candidate previews are sanitized and limited to 64 KiB each;
displayed findings are capped at 256 with omission markers. Validation uses the
complete input, and reviews exceeding 4,096 total findings are refused during
matching rather than after collecting an unrestricted finding list. These are
review previews, not document output. The source and candidate remain unchanged;
the view does not generate text.

Use Tab to switch panes, arrow keys to scroll, `?` for help, `r` to reload, and `q`
or Escape to quit. Reload is serialized and stale results are discarded. Ctrl+C
cancels the review. Terminal state is restored before worker cleanup. Editorial
lint cannot stop midway through its call; cancellation discards its finished
result. Local automated checks and a native Linux terminal smoke pass; completed
cross-platform terminal and accessibility acceptance remain pending.

Folder review discovers at most 4,096 entries, depth 8, and 64 MiB of text per
root. Source and candidate roots must be separate and cannot contain one another.
Candidates pair by exact relative path, including case. Skipped, unsupported,
missing, and unmatched entries are disclosed. Only the selected document is
linted or checked. A missing candidate leaves a source-only review and explicitly
reports that candidate validation and protected-term checking did not occur.

Use `[` and `]` to select the previous or next supported source document while
idle. `r` rediscovers the tree and reloads the exact selected path. `--document`
selects an exact supported relative path, including in plain-output mode. Each
selection reacquires retained file bytes and compares their digest with discovery;
links, aliases, drift, and required derivative decisions are refused.

## Output safety

`--output` writes to a **new** file. It refuses to replace an existing file and
never modifies your source. `--output -` sends the document to standard output
and moves the report to standard error so the two never mix.

Existing entries include dangling links. A missing output parent fails before
non-dry-run document input or generation work. `--dry-run` may still evaluate a
hypothetical output whose parent does not exist because it performs no document
write.

`--in-place` is the explicit recoverable exception. It accepts only a regular file
without symlink or hard-link ambiguity, retains `<name>.retonr-backup`, stages and
verifies the accepted bytes in the same directory, rechecks that the source still
matches the validated bytes, and then replaces the source path. Source drift fails
with `concurrent_modification`. Identical accepted bytes create no backup.

`--trace <path>` creates a new redacted record and never replaces a path. Known trace
collisions, `-`, and missing parent directories are rejected before a non-dry-run document
write. The trace cannot share the primary output or the in-place backup or staging
path.

Writing exact unescaped document bytes to a terminal requires `--raw-terminal
--yes` together. Either flag alone, or neither flag, writes escaped rendering
that cannot drive the terminal. This exists because untrusted text can carry
terminal control sequences. Inline path and metadata fields also use visible
single-line escapes. JSON string values use equivalent JSON escapes for bidi,
format, and invisible characters; parsing the JSON recovers the original value.

Directory dry-run resolves existing output ancestors before comparing roots. A
link alias cannot hide an output nested under the source, and a dangling link,
intermediate symlink, or non-directory ancestor at a mapped destination is
reported as blocked.

File reads validate retained regular-file handles around bounded input. Folder
reads retain the selected real root and parent directories and refuse indirect
descendants. Detected file or parent replacement returns a redacted
`concurrent_modification` error. On Unix, a FIFO substituted for an observed
regular file is refused without waiting for a writer. These are drift checks,
not an atomic snapshot or exclusion of concurrent writes.

## What will frustrate you, and why

These are known and expected. Reporting them again is not useful.

- **Almost any real paraphrase abstains.** The current evaluator accepts only
  literal, token-preserving changes such as punctuation and capitalization.
  Rewording a sentence is correctly rejected as an unverifiable change. Wider
  `--edit-level` values are reported and are not enforced yet. The calibrated
  semantic evaluator that would accept paraphrases is later work.
- **Abstentions name the kind and location, not the text.** A protected-value,
  structure, or unsafe-text abstention lists line, column, and kind. The report
  does not echo the protected bytes. `--diff` shows an escaped line comparison
  of accepted output, which is the original after an abstention.
- **`rewrite` refuses without a selected qualified local artifact.** That refusal
  is exit 3. It does not start a runtime. A retained fake-conformance development
  binding can still exercise the local path when that qualification is selected.
- **`--clipboard` and `--copy-output` refuse before any clipboard access.** Either
  flag is exit 3 with reason `clipboard_unavailable`. A source path named with
  the flag is left unread. `retonr rewrite` without a source or either flag
  remains a usage error.
- **Plain text only**, UTF-8, up to 16 MiB. Markdown and DOCX are later phases.
- **No profiles or style learning.** Deterministic editorial lint is available;
  it reports named patterns and does not identify an author or qualify a model.
- **The terminal UI is experimental and read-only.** Profiles,
  writes, and model generation are unavailable in this view. The complete terminal
  workbench and native desktop remain required before 1.0. The desktop is planned
  for Linux, macOS, and Windows without a browser frontend.

## What feedback is genuinely useful

In rough priority order:

1. **A wrong verdict.** A candidate that Retonr accepted but which actually
   changed a fact, quantity, link, or meaning. This is the most valuable report
   you can make. Include both documents if you can share them.
2. **A wrong abstention.** A candidate that only changed punctuation, spacing,
   or capitalization but was still rejected.
3. **Byte damage.** Any case where `--output` produced bytes that differ from
   the accepted candidate, or where an abstention did not return your original
   exactly. Compare with `cmp` or `fc`.
4. **Crashes, hangs, or panics**, especially on unusual input: very long lines,
   mixed newline styles, a byte order mark, unusual Unicode, or a file with no
   final newline.
5. **Platform behavior.** Long paths, locked files, read-only directories, paths
   with non-ASCII characters, and running under a pipe or redirect.
6. **Confusing output.** Places where the text report or an error message left
   you unsure what happened or what to do next.

Please do not report missing features that this guide already lists as not
implemented.

## How to report

Open an issue on the repository using the snapshot feedback template. Include:

- The tag and the commit from `BUILD-PROVENANCE.txt` in your archive.
- Your operating system and architecture.
- The exact command line you ran.
- What you expected and what happened.
- The `--format json` output where relevant.

Use synthetic or non-sensitive documents. Do not attach confidential material,
credentials, or personal data.

For a suspected security issue, do not open a public issue. Follow
[SECURITY.md](../SECURITY.md) and use GitHub private vulnerability reporting.

## Scope reminder

This snapshot is not a milestone release. No tagged version is supported for
production use. No schema, exit code, flag name, or output shape is frozen, and
any of them may change.
