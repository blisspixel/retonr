# Versioned roadmap

## Roadmap contract

This roadmap is a dependency order, not a calendar. It contains no duration or date
estimates. Research and implementation may run ahead during 0.x. Milestone
completion requires the named evidence, but an incomplete checkpoint does not block
reversible work in a later package. Irreversible publication, external data
collection, license acceptance, and network authority remain separately authorized
actions.

The [product and engineering invariants](invariants.md) apply to every phase. A
milestone may narrow scope or move work later. It may not weaken an invariant to
preserve a version number. ADRs and preview contracts remain revisable through 0.8;
0.9 is the compatibility-freeze and release-qualification phase. The
[phase execution plans](planning/README.md) define detailed work packages and
evidence.

The [current-state document](current-state.md) is the only authority for implemented
behavior. Roadmap content is planned until that document records exact verification
evidence.

## Product purpose

Retonr is a local-first copy editor. Its primary job is a light, subtle pass over
AI-assisted and rough drafts that removes AI-slop wording and tunes the text toward
the user's own style, while preserving meaning, voice, facts, and structure. Each
pass should change only a small fraction of the text and produce the smallest diff
that removes the named defects. It is not a regeneration tool.

In this roadmap, "rewrite" names the operation and the `rewrite` command, not a
heavy rewrite. The default edit level is `touch-up`. Larger edit levels
(`voice-pass`, `rewrite`, `reconstruct`) remain opt-in, bounded by the same fidelity
gates and layout budgets (character, expansion, and line limits), and are never the
default. `check` reports the share of text changed. An optional budget can abstain.
An in-memory style-feature distance has no acceptance authority.

More natural wording may also make edited text read as less machine-like. That is a
welcome side effect of better editing, not a roadmap objective. No milestone targets
detector results or watermark removal, and the standing rules against detector
optimization below apply to every phase. A light-touch edit is not designed to, and
is not claimed to, remove a provider mark, and Retonr does not test for one.

## Order of operations

```mermaid
flowchart LR
    V01["0.1 deterministic core"] --> V02["0.2 excellent plain-text CLI"]
    V02 --> V03["0.3 profiles and terminal UI"]
    V03 --> V04["0.4 bounded Markdown"]
    V04 --> V05["0.5 calibrated quality and runtime breadth"]
    V05 --> V06["0.6 agent tool and portable plugins"]
    V06 --> V07["0.7 bounded DOCX"]
    V07 --> V08["0.8 native desktop"]
    V08 --> V09["0.9 contract freeze and release qualification"]
    V09 --> V10["1.0 reference product"]
```

This order encodes five deliberate choices:

1. The CLI proves every core workflow before another presentation layer exists.
2. Agent use builds on the CLI and application service before desktop work begins.
3. Standard input MCP and portable Agent Plugin packages precede local HTTP.
4. Document formats graduate by explicit preservation capability, never by file
   extension alone.
5. The native desktop application consumes proven contracts and contains no second
   implementation of the product.

## Execution waves

This is the operating order for the remaining product. It is a dependency order.
It contains no duration estimates and no calendar. A wave starts after the waves
it depends on. Model-free waves may land while the Linux runtime evidence attempt
continues. None of those waves completes a qualified rewrite, and none of them
claims that one exists.

| Wave | Depends on | Work | Done when |
| --- | --- | --- | --- |
| 0. Claims and ledger | None | Record reviewed provider-marking changes. Say, next to the edit levels, that a light-touch edit is not mark removal | The ledger matches the reviewed primary sources, and the edit-level and inspect notices say Retonr does not remove or test for a provider mark |
| 1. Lint ordinals | The generalized lint families | Keep phrase and window evidence ordinals exact without rescanning the preceding input for every hit. Stop later emission after the finding cap is known | Dense repeated prose stays linear in ordinal work, and a cap of one stops further emission |
| 2. Edit measurement | The model-free `check` report | Report the share of text changed. An optional change budget can abstain. A first in-memory style distance has no acceptance authority | Fixtures cover a small change and a larger one. Style distance cannot accept or rank a candidate |
| 3. CLI voice | Model-free `check` and `lint` reports | Usage errors name the problem. Reports lead with the verdict. A one-line fidelity receipt states what was preserved | Text and JSON reports agree, and help leads with working examples |
| 4. TUI review | Wave 3 verdict language and the experimental read-only TUI | Show the same located, wrapped verdict in the terminal workbench | The TUI and CLI agree on shared fixtures, and Escape closes help |
| 5. Link hygiene | A report that can name a located finding | Report tracking parameters. Remove a documented referral tag only when the user asks | Unasked checks leave the link bytes unchanged |
| 6. Edit receipt | Wave 2 change share | Opt-in local receipt for a `check` the user keeps | The receipt records the local transformation. It is not an authorship certificate |
| 7. Policy and housekeeping | Wave 0 claim text | Provenance-policy notes for the reviewed US items, and session rules that look for unfinished work | The policy states the legal boundary without turning it into a product promise |
| 8. Toolchain | None. Land it before a retained runtime build if the pin will change | Move to the newest maintained stable Rust that passes the quality gates, and fix the new findings | The pin, lockfile, and clean lint are on main. A later runtime build uses that pin |
| 9. Runtime mark disclosure | The `doctor` surface, before any path is called qualified | Show `unresolved` when marking assurance is missing. Do not treat a missing assurance record as unmarked | Every current path stays unresolved until a reviewed record says otherwise |
| 10. Qualified plain-text rewrite | Waves 0 and 9 for honest claims. Wave 8 when the pin changes first | The build-queue evidence below: fresh runtime build, reviewed observations, terminal qualification, one exact Linux pair, and the CLI offline repeat | A clean install rewrites one real UTF-8 document and repeats offline. No earlier wave is a substitute |
| 11. Polished CLI beta | Wave 10, and waves 2 through 6 | Files, folders, budgets, progress, cancellation, safe output, recovery, and the same fixtures on supported platforms | The generation workflow is documented and recoverable without a second engine |
| 12. Profiles and terminal workbench | Wave 11 | Finish 0.3 profiles, interviews, and the interactive workbench. Then paste plain text, run the light pass, and copy the accepted result | Profile gain is measured without a fidelity regression. Paste uses the qualified operation |
| 13. Bounded Markdown | The plain-text fidelity gates | Graduate one Markdown capability at a time under 0.4 | Advertised fixtures preserve structure and non-target bytes |
| 14. Quality and runtime breadth | One qualified path | 0.5 calibration, a second runtime, and the fuller marking-capability matrix | Two paths pass their matrices. Marking diagnostics stay off the live ranking path |
| 15. Agent tool | The CLI machine contract from the polished beta | 0.6 standard-input MCP, skills, and the portable plugin package | Equivalent requests agree across the advertised interfaces, with outbound network blocked |
| 16. Bounded DOCX | The Markdown graduation method | 0.7 declared DOCX subset, then cross-format folder transactions | Unsupported packages fail with no partial output |
| 17. Native desktop | Proven CLI and TUI contracts | 0.8 accessible native application, then desktop drop, paste, and copy | The desktop adds no second validation or generation implementation |
| 18. Contract freeze | The required 1.0 capabilities | 0.9 schema freeze and signed release qualification on Linux, macOS, and Windows | Every advertised combination has an exact qualification record |
| 19. Reference 1.0 | Wave 18 | The 1.0 gates in this roadmap | Stable contracts, three surfaces, and two qualified runtime paths |
| 20. After 1.0 | The stable core | Broaden one qualified capability at a time. Bounded PPTX waits until the DOCX package contract exists, and it is outside 1.0 | Each added capability has its own preservation evidence |

Waves 0, 1, 2, 3, 4, 5, 6, 7, 8, and 9 have landed on main. Later waves stay open until
their acceptance evidence is on main.

## Where the plan stands

Wave 10 is the next proof. It is items 1 through 5 in the
[current build queue](#current-build-queue): a fresh Linux runtime build, reviewed
observations, terminal qualification, one exact runtime and model pair, and a
clean-install rewrite that repeats offline. A Windows session cannot close that
proof. Model-free lint and CLI honesty may land beside it. That work does not
increment the wave number, and it does not qualify a rewrite.

| Issue | Wave | What stays blocked |
| --- | --- | --- |
| #134 | Tracker | The historical table in the issue is not the current assignment. This section is the current order |
| #135 | 12 | The CLI refuses `--clipboard` and `--copy-output` before any clipboard access. Paste and copy-back still wait on wave 10 and on profiles |
| #136 | 20 | Bounded PPTX waits on the DOCX contract and is outside 1.0 |

Waves 11 through 20 start only after the waves they depend on. Do not start paste,
Markdown, profiles, a desktop, or PPTX in place of wave 10.

## Product delivery checkpoints

Track progress by demonstrated user outcomes alongside the versioned engineering
milestones. An implemented contract, passing fixture, or durable evidence record
does not complete a checkpoint without the named end-to-end evidence. The
[product capability table](product.md#10-product-boundary) remains the single 1.0
scope definition; these checkpoints do not remove required capabilities.

| Checkpoint | User outcome and completion evidence | Current position |
| --- | --- | --- |
| Working Linux plain-text rewrite | From a clean local installation, explicitly import the exact runtime and model, qualify the combination, rewrite a real UTF-8 document through the CLI, preserve its protected content, show the change report, and repeat offline; retain actual runtime, quality, cancellation, failure, and resource evidence | Open: deterministic CLI operations work, but no runtime and model combination is qualified and the CLI does not generate |
| Polished CLI beta | The same generation workflow handles files and folders with explicit budgets, progress, cancellation, safe output, actionable diagnostics, recovery, and documented setup; supported CLI platforms pass equivalent acceptance fixtures | Open: useful model-free file and folder checks exist; generation, setup, and cross-platform workflow qualification remain |
| Complete product beta | Terminal UI, profiles and typed interviews, declared Markdown and DOCX subsets, two qualified runtime paths, independently earned language support, agent integrations, and an accessible native desktop satisfy the required product capability rows | Open: these broader product workflows are not complete |
| Production 1.0 | Exact signed distributions pass clean installation, offline use, upgrade, migration, interruption, recovery, removal, compatibility, accessibility, security, fidelity, quality, and resource qualification on every advertised platform | Open: release qualification has not begun for a complete product |

The immediate priority is the first checkpoint. Close runtime observation and
review, durable judge settlement, and the final qualification relationship only
as needed to demonstrate that workflow. Then expose the qualified application
operation through the CLI and retain a real offline rewrite acceptance run before
expanding the format or presentation surface. Synthetic native fixtures are useful
regressions but cannot substitute for the real runtime and model run.

Every implementation batch should state which checkpoint it advances, its
observable result, its evidence, and its remaining blocker. Count library and
schema work as supporting infrastructure. Do not infer a release percentage from
test count, coverage, line count, or the current version number. Any informal
completion estimate is a judgment about unfinished product scope, not a measured
release guarantee.

## Current build queue

Milestone 0.1 technical evidence is complete, and reversible 0.2 implementation is
active under the roadmap's run-ahead policy. Milestone 0.1 remains open until its
release closeout is tagged and published. INV-Q04 applies from the first completed
0.2 closeout. The 1.0 include list lives in the
[product 1.0 capability table](product.md#10-product-boundary). The
[execution waves](#execution-waves) are the operating order. The numbered list
below is the wave 10 evidence sequence and the milestones that follow it. The completed reversible
[evidence closure and CLI batch](planning/0.2-evidence-and-cli-batch.md) closes
three independent implementation gaps:

| Area | Implemented result | Why |
| --- | --- | --- |
| Qualification closure | Bind live candidate batch sets to exact durable target receipt sets | Persistence alone cannot establish the operation and repetition relationship |
| Runtime evidence | Independently verify and retain the exact admission evidence tree | Runtime review needs a trustworthy byte closure before it can derive admission |
| Plain-text CLI | Lint folders with bounded discovery and safe reports | Users can review document collections now, without waiting for model qualification |

One qualified Linux generation path remains the milestone outcome. Profiles,
additional formats, and desktop work follow its completion evidence.
The current [durable evaluation and folder checks batch](planning/0.2-durable-evaluation-and-folder-checks.md)
adds initial inert runtime evidence publication, deterministic settlement, and
paired-folder candidate checks. The successor
[judge settlement and runtime observations batch](planning/0.2-judge-settlement-and-runtime-observations.md)
adds durable managed judge settlement, unreviewed runtime observation records,
retained CLI reads, and public evidence composition in the synthetic native fixture.
The fourth adds the experimental read-only terminal workbench and an inert all-pass
review compiler over existing opaque controls. Fresh real-runtime evidence,
independently reviewed semantic controls, and the final qualification closure remain
next.
The active [folder workbench and durable repeatability batch](planning/0.2-folder-workbench-and-repeatability.md)
adds bounded folder navigation, shared headless review, successful-ledger
persistence, Passed repetition settlement, and transactional complete repeatability
manifest publication. Its follow-up adds shared retained-file intake and atomic
resource-phase publication, with fixed-recipe bootstrap execution and exact
compiler-library grants. An earlier exact frozen-source bootstrap pair executed
both independent roots, published all four retained programs, and passed public
establishment and live revalidation. A subsequent real-runtime attempt exposed a
bootstrap preparation and startup deadline mismatch. The helper now separates
the existing preparation and handshake phases without widening their committed
limits. Fresh exact-source runtime comparison and cold readback remain required.
See the exact revision and evidence scope in
[current implementation state](current-state.md).

Failed resource qualification can now close into an inert Rejected record with
human review Skipped. This completes a negative terminal path; reviewed positive
human evidence and the final live qualification authority remain unfinished.

The shared desktop foundation now includes typed selection, metadata decisions,
bounded catalogs, and latest-only asynchronous review. CLI inspection and folder
discovery consume the shared policies. The next presentation step is a reversible
native window and accessibility experiment, followed by actual platform evidence;
these headless components do not close the native desktop checkpoint.

1. Retain fresh controlled-build evidence for the real Linux runtime candidate.
   The historical source build is not retained evidence. The helper now keeps the
   preparation deadline separate from the child handshake and drains a final
   control frame before reporting peer hangup. Those fixes do not replace the
   retained build. Run the frozen-input build, independent byte comparison,
   publication, and cold readback before review. Preserve the original
   preparation, startup, child-execution, and whole-operation limits, and derive
   retained budget metadata directly from the verified plan.
2. Complete real managed observations and semantic runtime review. Preserve the
   unreviewed observation path and require independently reviewed cloud-disable,
   startup, native-load, source-lineage, isolation, and cleanup relationships before
   admission. Do not populate production approval policies from synthetic fixtures.
3. Complete terminal generation qualification over the settled candidate,
   deterministic, managed judge, repeatability, resource, and reviewed human-phase
   evidence. Retain exact operation identities, original deadlines, fresh readback,
   and independent finalizers. A durable row cannot recreate live authority.
4. Qualify one exact Linux runtime/model combination against the frozen fidelity,
   quality, resource, cancellation, and offline requirements. Judge observations are
   probabilistic triage; they cannot override deterministic failure or establish
   formal semantic guarantees. Any artifact acquisition remains separately scoped.
5. Expose that qualified operation through the plain-text CLI and retain the first
   complete clean-install and offline-repeat rewrite run. Preserve useful current
   model-free checks, folder reports, non-destructive output, diagnostics, migration,
   recovery, and deterministic unsupported-platform behavior.
6. Close the polished CLI beta with reviewed setup, files and folders, progress,
   budgets, cancellation, safe output, and recovery. Use shared application events
   to extend the implemented experimental read-only TUI and build an early native
   desktop accessibility spike without implying unavailable generation or format
   support.
7. Complete profiles and the terminal workbench, then graduate Markdown, quality and
   runtime breadth, agent integration, and DOCX through their versioned capability
   evidence. Complete the accessible native desktop before 1.0. All presentation
   layers use the shared application core.
8. Freeze only proven contracts and qualify exact signed release artifacts across
   Linux, macOS, and Windows, including installation, offline use, update, migration,
   interruption, recovery, removal, accessibility, and security.

Detailed trust-boundary and schema dependencies live in the
[runtime admission plan](planning/0.2-runtime-admission.md),
[generation qualification plan](planning/0.2-generation-qualification.md),
[phase execution plans](planning/README.md), and authoritative
[current state](current-state.md). Keep implementation history and exact evidence
there rather than expanding this product queue with completed internal interfaces.

Items 1 through 5 above are wave 10. They need a Linux host and a retained runtime.
Items 6 through 8 follow that proof.

This sequencing makes three independent outcomes visible in every release report:

- Fidelity: facts, literals, structure, formatting, and protected content remain
  within the qualified contract.
- Editorial quality: accepted output contains fewer named, explainable slop patterns
  without introducing neighboring defects, through minimal edits rather than broad
  regeneration.
- Personal fit: accepted output better follows authorized user evidence and explicit
  preferences than the strongest simpler baseline.

No blended score can trade fidelity for editorial quality or personal fit.
Deterministic fidelity and structure gates run first. A version-locked local model
judge may triage blind, randomized, order-swapped disagreements, but it cannot
override a hard failure or replace human release adjudication.
The [hybrid rewrite evaluation plan](research/2026-08-21-hybrid-rewrite-evaluation.md)
defines the corpus partitions, score ordering, judge protocol, and report shape.

## Version policy

- `0.x` releases may change preview contracts with documented migrations.
- Stable machine fields are removed only through an explicit compatibility policy.
- `1.0` freezes the supported CLI JSON, profile, rewrite-record, MCP, Agent Plugin,
  local API, and document capability contracts under semantic versioning.
- Experimental models, runtimes, formats, languages, strategies, and protocol
  revisions remain visibly labeled and outside stable claims.
- Every release identifies exact supported platforms, artifacts, runtimes,
  execution classes, formats, languages, schemas, and protocol revisions.
- Every completed milestone is released from a clean passing main revision. Main is
  kept releasable, and unfinished work remains disabled or experimental.
- Shipping inputs use the newest reviewed stable or generally available versions
  that pass qualification. Preview inputs require explicit isolation and never float.
- Dependencies are added only for a necessary owned capability and removed when that
  capability no longer justifies their supply-chain and maintenance cost.

## 0.0: Product and engineering foundation

### Outcome

A reviewable Rust workspace and documented product contract exist before model or UI
complexity is introduced.

### Required evidence

- Product definition, exclusions, architecture, threat model, evaluation policy,
  quality standard, and decision-record process
- Pinned Rust toolchain and explicit workspace dependency direction
- Windows, macOS, and Linux continuous-integration skeleton
- Repository policy checks for prohibited attribution, emojis, dash characters,
  warnings, oversized modules, and broken local documentation links
- Deferred public-release gates for name, licenses, packages, and model artifacts

### Completion evidence

- The thesis is fidelity-gated and does not promise universal semantic equivalence,
  detector evasion, human authorship, or provider-record deletion.
- Local-first behavior and provider-neutral boundaries are explicit.
- Documentation and repository policy checks pass.

## 0.1: Evaluation and deterministic contracts

### Outcome

The complete rewrite transaction can be tested without a model, network, profile,
or user interface.

### Required evidence

- Versioned types for documents, units, plans, candidates, gates, outcomes, errors,
  and redacted rewrite records
- Plain-text parsing and byte-preserving reassembly
- Protected values, sentinels, exact literal checks, structure gates, semantic
  assessment port, and lexicographic candidate selection
- Document-atomic abstention that returns the exact original
- Positive paraphrases, semantic hard negatives, properties, golden fixtures, fuzz
  targets, and coverage reporting
- Deterministic fake generation and evaluation backends with cancellation

### Completion evidence

- Every failure and abstention has a stable category and reason.
- Deterministic regression suites contain no known critical failure.
- Byte identity and process behavior pass on Windows, macOS, and Linux.
- Overall implemented Rust line coverage is at least 80 percent and critical paths
  meet their higher target.

## 0.2: Grounded engine and excellent plain-text CLI

### Outcome

A user can install or select one qualified local generation path and complete every
plain-text rewrite, inspection, model-management, and recovery workflow from a
polished CLI.

### Required work

- Neutral inference, embedding, installed-artifact, qualification, and activation
  ports with conformance fakes
- Exact runtime, artifact, tokenizer, prompt-template, parameter, and execution-class
  identity before and after generation
- One qualified local adapter, starting with one exact Retonr-managed Ollama package
  on Linux where host namespace policy permits, or a later pinned llama.cpp sidecar
  with equivalent retained evidence
- Existing offline import, inventory, pending-operations, reconcile, remove, and
  recover-removal commands, followed by explicit model list, inspect, recommend,
  download, verify, evaluate,
  qualify, activate, deactivate, and remove commands
- Hardware-aware recommendations that never silently activate or downgrade
- Capability-specific open-weight recommendations for conservative editing,
  personal style, editorial quality, long-document planning, supported languages,
  structured output, and independent evaluation
- One grounded generative strategy through the shared validation cascade
- File and multiline standard input, files as output, human output, versioned JSON,
  diff, dry-run, check, trace summary, cancellation, and fail-on-abstain behavior
- Pre-model plain-text inventory for supported Content Credential wrappers,
  byte-order marks, invisible controls, metadata sidecars, and external references,
  with explicit derivative decisions and no blanket character stripping
- Non-destructive file and directory discovery with a reviewable manifest, separate
  destination root, source digests, collision rules, and document or selection
  atomicity for the formats supported at this phase
- Safe terminal rendering and exact raw output only to a non-terminal sink or an
  explicit double opt-in
- Shell completions, manual pages, stable diagnostics, and actionable recovery
- OS-enforced proof that all participating Retonr and runtime processes complete the
  qualified workflow after explicit artifact setup with non-loopback outbound
  connections denied and only the exact configured local transport allowed

### Completion evidence

- Clean installations complete every documented workflow supported on that platform
  on Windows, macOS, and Linux. Unsupported managed-execution paths fail
  deterministically without fallback and identify the supported Linux path.
- Structured output, exit categories, pipes, hostile controls, line endings, broken
  pipes, cancellation, and recovery pass process-level compatibility fixtures.
- The exact qualified Linux model combination meets predeclared fidelity, coverage,
  latency, memory, and artifact-drift gates on at least one documented laptop class.
  Windows and macOS complete their supported model-free, administration, recovery,
  and deterministic unsupported-path fixtures without implying qualified generation.
- A model failure cannot bypass validation, corrupt input, or activate an unqualified
  fallback.
- The CLI is complete enough to serve as the reference surface for later adapters.

## 0.3: Inspectable personal profiles and terminal workflows

### Outcome

Authorized writing evidence and explicit preferences produce a reversible profile
that improves owner preference over the strongest simple baseline. A terminal UI
provides an interactive workbench over the same proven application operations as
the scriptable CLI.

An experimental read-only TUI is implemented ahead of this phase: single-file
source inspection, editorial lint, and supplied-candidate checks through the shared
application services, with bounded sanitized previews and a plain-output fallback.
Local service, presentation, process, and Linux terminal checks pass. It does not complete the profile workbench,
qualified generation, or desktop requirements.

### Required work

- SQLite migrations, immutable profile versions, provenance, consent, and deletion
- Interpretable style observations with confidence and sample counts
- User-declared rules, enforcement levels, conflict detection, and channel overlays
- Versioned editorial-lint rules with exact findings, context exclusions, profile
  overrides, explanations, and source versus output reports, targeting modern AI writing
  residue: conversational openings, sycophancy, throat-clearing, contrastive framing,
  superficial structure, hollow transition markers, prefabricated metaphors, em dash
  overuse, passive assertion, and rule-of-three cliches
- A bounded editorial pattern graph with stable relationship IDs, canonical ordering,
  explicit exclusions, and no detector, watermark, model-family, or authorship fields;
  explicit rejection of stochastic "humanizer" synonym scrambling in favor of deterministic
  fidelity preservation and authentic personal voice transfer
- A versioned editorial-quality corpus with positive findings, clean contextual
  counterexamples, protected contexts, and no authorship labels
- Bounded retrieval with exact embedding identity, eligibility filters, diversity
  caps, topic controls, canaries, and cross-profile leakage checks
- Typed interview and scenario acquisition using the same evidence schema as any
  later input mode
- Append-only time-aware preference events, immutable projections, valid-time and
  conflict edges, and deterministic reconstruction without requiring a graph store
- Explicit feedback that cannot contaminate the authorized evidence corpus
- Complete profile create, inspect, edit, compare, ingest, export, import, restore,
  reindex, revoke, and delete workflows through the CLI
- Interactive terminal workbench for document and folder selection, capability
  inspection, explicit runtime/model/profile choice, source and candidate review,
  safe output, progress, cancellation, diagnostics, and recovery
- Shared application operation IDs and events across CLI and TUI, with no second
  validation, model-management, qualification, or persistence implementation
- Keyboard navigation, terminal resizing, plain-text accessible fallback, hostile
  content rendering, terminal restoration after failure, and non-TTY refusal
- Permit a reversible native-desktop shell and accessibility spike after the CLI
  beta proves the shared operation contract; full desktop qualification remains 0.8
- Canonical versioned JSON export remains authoritative; define a content-minimized
  projection boundary for later portable knowledge formats
- Document analysis and a bounded typed editorial brief that asks only high-value,
  answerable questions and never silently promotes document choices to the profile

### Completion evidence

- Blind held-out evaluation shows a meaningful owner preference gain without a
  material fidelity regression.
- Topic-held-out, rare-phrase, canary, and cross-profile extraction thresholds pass
  with sufficient evidence.
- Generated candidates never become evidence implicitly.
- Migration, rollback, export, import, revocation, deletion, and reindex pass on all
  supported operating systems.
- CLI and TUI produce equivalent records and output for shared conformance fixtures;
  cancellation, failure, recovery, keyboard navigation, and terminal restoration
  pass on Windows, macOS, and Linux for each supported capability.

## 0.4: Bounded Markdown

### Outcome

Retonr rewrites a deliberately small Markdown subset through source splicing while
preserving structure and every non-target byte it claims to preserve.

### Required work

- Pinned CommonMark revision, parser, extensions, and versioned capability matrix
- Explicit UTF-8 source ranges for eligible prose in paragraphs and headings
- Protection of code, HTML, links, destinations, autolinks, reference definitions,
  and unsupported constructs
- Preflight and protection for supported structured-text provenance blocks,
  signatures, external manifests, and unknown preservation-critical comments
- Context-aware escaping, reverse-order edit application, output reparse, structural
  fingerprint comparison, and untouched-byte verification
- Official, malformed, Unicode, control, line-ending, final-newline, property,
  differential, and fuzz fixtures
- Feature graduation process that adds one syntax capability at a time

### Completion evidence

- Every advertised fixture preserves structure and non-target bytes exactly.
- No supported case introduces executable syntax or changes a protected target.
- Unsupported syntax receives no false preservation claim.
- Every fixed structure defect has a minimized regression fixture.

## 0.5: Calibrated quality and provider-neutral runtime breadth

### Outcome

The engine has a measured fidelity envelope, more than one user-controlled execution
path, and no dependency on a provider-specific output policy.

### Required work

- Calibrated semantic evaluator ensemble with false-acceptance, coverage, selective
  risk, and confidence reporting
- Literal and constrained strategies plus any higher-risk strategy behind an
  explicit experimental capability
- Router that can increase strictness but cannot bypass the shared cascade
- Unit and region atomicity with consistency, cross-reference, reassembly, and
  partial-result fixtures
- Exact controlled artifacts qualified across a pinned llama.cpp sidecar and at
  least one independently managed local service where licenses permit
- A narrow completed-response adapter for explicitly configured user-controlled
  loopback endpoints, qualified independently from local process adapters
- Cross-runtime, cross-backend, quantization, accelerator, language, and
  mixed-language differential suites
- Qualified editorial-lint rules, pattern relationships, and document-level
  repetition checks that can guide eligible candidates only after every fidelity
  gate passes and only after beating the simpler flat-rule baseline
- Runtime capability records that disclose known source marking, provenance,
  moderation, remote logging, or silent transformation behavior
- Experimental native adapters and shared conformance results for the current major
  user-controlled runtimes: Ollama, pinned llama.cpp, LM Studio native v1, vLLM,
  and MLX LM where the operating system and runtime capabilities apply
- A runtime status matrix that labels every named path as qualified, experimental,
  or unsupported with an exact reason. Generic OpenAI-compatible transport never
  substitutes for runtime-specific identity.
- An optional post-acceptance provider-mark diagnostic boundary. A provider adapter
  is eligible only after its supported interface and technical scope are published.
  It is off by default, requires explicit network authority, compares only the
  frozen source and final accepted text, and cannot affect generation, retries,
  ranking, acceptance, profiles, or style learning.
- Cumulative runtime assurance evidence that inventories every known insertion
  point, proves offline local execution where claimed, captures output boundaries,
  runs differential fixtures, and invalidates on artifact or configuration drift
- No first-party watermark, provider attribution, hidden source marker, or detector
  score objective in generated output
- Scheduled fuzz, mutation, cancellation, resource, latency, and memory testing
- Hierarchical long-document planning, bounded unit context, region consistency,
  document verification, and measured context-window qualification as defined by
  the [document transaction contract](document-transactions.md)
- Bounded CPU parallelism for independent unit validation, folder hashing, and
  deterministic evaluation cases, with results joined by stable identifiers.
  Retained inference sessions, managed isolation, and exclusive lifecycle remain
  serial. The worker cap is explicit and must not oversubscribe cores already used
  by a generating local runtime.
- Evaluation of document-derived clarification against no-question, fixed-question,
  and full-brief baselines under the
  [guided editorial brief contract](editorial-brief.md)

### Completion evidence

- Predeclared fidelity and transformation-coverage thresholds pass on the locked set.
- At least two independently controlled runtime paths pass their exact qualification
  matrices without silent fallback.
- Every current major-runtime candidate has an explicit 0.9 disposition with retained
  native identity and conformance evidence or a documented unsupported reason.
- A loopback API-backed runtime path is opt-in, names its process and retention
  boundary, and cannot become the default through discovery or failure recovery.
- Adding a strategy or runtime improves a measured outcome without weakening the
  fidelity floor.
- Detector and source-signal diagnostics remain research-only and cannot rank live
  candidates.
- Any shipped provider-mark adapter reports only scheme-specific results under an
  exact detector identity. It cannot report authorship, human origin, universal
  watermark removal, or a detector-clean success state.
- Editorial-lint improvements are reported by named rule and never presented as an
  AI-authorship verdict.
- Public watermark fixtures, synthetic keys, complete-procedure calibration, attack
  studies, and local runtime audits are reproducible from frozen research bundles
  with no callable edge into the live product.

## 0.6: Agent tool, MCP, and portable Agent Plugins

### Outcome

Agents can use Retonr as a secure local tool through a stable machine contract,
standard MCP, and a portable Agent Plugin package without duplicated product logic.

### Ordered work

1. Freeze and publish the CLI machine contract used by local agent subprocesses.
2. Add MCP over standard input using an exact supported protocol revision.
3. Publish narrow routine-rewrite and privileged profile-management Agent Skills.
4. Package the skills and MCP server as a version-pinned Agent Plugins working-draft
   package with canonical schemas and path-containment tests.
5. Run official protocol validation and named-client compatibility fixtures.
6. Spike exact Open Knowledge Format 0.2 export for research claims, support
   matrices, and redacted profile-policy views without making OKF a storage or
   authority dependency.
7. Add the authenticated first-party loopback API only for consumers that cannot use
   a subprocess.
8. Add MCP Streamable HTTP only after standard input behavior is conformant and its
   separate authorization and browser-origin risks are tested.

### Required controls

- One application service and shared versioned data transfer objects across CLI,
  MCP, skills, plugins, and HTTP
- Separate routine rewrite, profile read, profile mutation, learning, and
  administration authority
- Protocol-clean standard output, redacted standard error, bounded frames, queues,
  schemas, results, deadlines, and cancellation
- Current MCP request metadata, discovery, versioning, statelessness, and transport
  behavior pinned to a reviewed specification revision
- Agent Plugins `plugin.json`, `skills/`, and `mcp.json` fixed-location packaging
  pinned to a reviewed schema version
- Optional OKF bundles pinned to a reviewed specification revision, with inert
  import, preservation of unknown fields, privacy review, and no authority inferred
  from `generated`, `verified`, trust, executor, or attester fields
- Package-root containment for symlinks, junctions, reparse points, commands,
  working directories, references, assets, and scripts
- No embedded credentials, automatic schema fetching, shell command strings, remote
  dependency fetch, or authority inferred from package metadata
- Shared success, unchanged, abstained, unsupported, cancelled, and failed fixtures
- Thin packages that call the application service and contain no validation, profile,
  model, or format implementation

### Completion evidence

- Equivalent owned requests produce equivalent outcomes, reasons, digests, and
  rewrite records through every advertised interface.
- Official applicable conformance and named-client compatibility tests pass for the
  exact pinned revisions.
- Invalid plugin components fail at the narrowest specified boundary without
  disabling independent valid components.
- Routine agent installation grants no profile mutation or administration authority.
- All examples work locally with outbound network access blocked.

## 0.7: Bounded DOCX

### Outcome

A declared subset of unencrypted DOCX content can be rewritten without corrupting
the package or making a broad formatting-preservation claim.

### Required work

- Bounded OPC and XML reader, transform, and package verification
- Initial eligibility for main-story paragraphs, table cells, and homogeneous run
  formatting only
- Protection or rejection for macros, encryption, signatures, fields, tracked
  changes, content controls, drawings, equations, embedded objects, and external
  relationships
- Explicit inventory and derivative handling for supported OOXML signatures,
  properties, package metadata, C2PA carriers, and unknown package parts
- Untouched-part hashes, relationship and content-type checks, secure XML and ZIP
  limits, and application reopen fixtures
- Capability reporting and incremental WordprocessingML feature graduation
- Agent and CLI byte-transfer contracts that never accept arbitrary local paths
- Cross-format folder transactions with staged outputs, recovery manifests, exact
  per-document outcomes, and machine-readable change reports

### Completion evidence

- Every advertised feature passes package, structure, formatting, reopen, and
  fidelity fixtures.
- Unsupported documents fail safely with no partial output or source overwrite.
- Every fixed package or formatting defect has a minimized regression fixture.
- Cross-platform CLI and agent conformance remains equivalent.

## 0.8: Native desktop application

### Outcome

A polished installed desktop application exposes the already-qualified rewrite,
profile, format, and model workflows on Windows, macOS, and Linux without an embedded
browser or hosted web application.

### Required work

- Architecture decision selecting a maintained native Rust UI stack after comparable
  accessibility, text, visual, packaging, licensing, and platform spikes
- Native application shell with no webview, HTML renderer, JavaScript frontend,
  local web server, or ordinary-operation HTTP dependency
- Rewrite workbench with accessible side-by-side and linear diffs
- Profile, model, artifact, capability, privacy, history, and diagnostics workflows
- Explicit operation IDs, monotonic state transitions, cancellation, and stale-event
  rejection across the native presentation boundary
- Native menus, dialogs, shortcuts, drag and drop, file associations, clipboard,
  theme, scale, input-method, international text, and platform packaging
- Complete keyboard operation, screen-reader semantics, contrast, reduced-motion,
  zoom, focus, and error-recovery testing
- Signed test builds, update and recovery spike, visual regression fixtures, and real
  screenshots from passing builds

### Completion evidence

- The native application contains no independent product or validation logic.
- Core workflows pass automated and named manual accessibility review on every
  supported platform.
- Functional, visual, installation, update, recovery, migration, offline, and removal
  tests pass for the exact platform matrix.
- Generated or imported content is rendered as untrusted text, never executable UI
  markup.

## 0.9: Contract freeze and release qualification

### Outcome

The smallest complete product contract is frozen, packaged, independently
reproducible, and supported by retained cross-platform evidence.

### Required work

- Promote proven preview schemas to stable versions and publish compatibility and
  migration ranges
- Freeze profile, evidence, rewrite-record, CLI JSON, MCP, Agent Plugin, local API,
  model manifest, qualification, and document capability schemas
- Clean-install, exact-version, offline import, offline operation, update,
  interruption, migration, platform-specific recovery, rollback where supported,
  uninstall, and residue rehearsals
- Signed Windows artifacts, signed and notarized macOS artifacts, and verifiable
  signed Linux artifacts for the declared architectures
- Software bill of materials, licenses, checksums, attestations, support matrix,
  security policy, disclosure path, and known limitations
- Locked fidelity, style, leakage, latency, memory, accessibility, agent, document,
  runtime, and platform qualification with exact release artifacts
- Public documentation and screenshots that describe only implemented behavior

### Release-candidate evidence

- No open critical security, fidelity, data-loss, privacy, accessibility, license,
  packaging, migration, or compatibility defect remains.
- All stable contracts pass backward-compatibility suites.
- Every advertised combination has an exact qualification record.
- Formatting, strict linting, repository policy, tests, coverage, documentation,
  dependencies, advisories, licenses, fuzzing, mutation, packages, and platform jobs
  pass for the release candidate.

## 1.0: Reference-grade local re-expression product

Version 1.0 is the first stable contract, not the point where the first useful build
appears. "Re-expression" here means a light copy-edit pass by default; larger edit
levels remain opt-in and bounded.

### Required capabilities

- Exceptional documented and scriptable CLI on Windows, macOS, and Linux
- Interactive terminal UI sharing the CLI's application operations and evidence
- Accessible native desktop application built without a browser-based frontend
- Inspectable, reversible, provenance-backed personal profiles
- Qualified plain text, declared Markdown, and bounded DOCX copy editing
- Non-destructive file and folder transactions with bounded long-document passes,
  staged output, explicit atomicity, recovery, and exact change reports
- Deterministic gates, calibrated semantic assessment, lexicographic selection, and
  honest abstention
- Explainable editorial lint with user-controlled rules, context exclusions, stable
  findings, and no AI-authorship verdict
- At least two independently controlled and qualified runtime paths, including a
  pinned portable local path
- Explicit user-controlled loopback runtime endpoint support behind a named adapter
  and identity boundary
- Hardware-aware recommendations with no silent artifact, runtime, quantization,
  context, language, privacy, or execution-class downgrade
- Stable rewrite records and privacy-preserving diagnostics
- MCP over standard input, portable Agent Skills, and a validated Agent Plugin
  package for exact documented revisions
- Authenticated loopback API and qualified MCP Streamable HTTP where retained client
  evidence justifies them
- Signed cross-platform distributions and verified no-admin installation paths
- Offline operation after explicit artifact setup or offline import
- No first-party output watermark, provider attribution, generated-by marker, or
  hidden detector optimization

### Release gates

- Locked evaluation meets published fidelity, coverage, style, leakage, latency,
  memory, and resource thresholds.
- CLI, TUI, native desktop, MCP, Agent Skills, Agent Plugin, API, and document adapters agree on
  shared conformance fixtures.
- Every supported platform passes installation, operation, update, migration,
  recovery, cancellation, and removal testing.
- Accessibility passes automated checks and named manual keyboard and screen-reader
  review on each supported platform.
- Overall implemented Rust line coverage is at least 80 percent and critical paths
  meet higher targets.
- Threat model, legal review, privacy documentation, artifact manifests, security
  policy, supply-chain evidence, and public limitations are complete.
- Every invariant in [the invariant register](invariants.md) has retained release
  evidence or an explicit not-applicable rationale.

## Beyond 1.0

Post-1.0 work remains dependency ordered and must preserve the stable core:

1. Broaden Markdown and WordprocessingML one qualified capability at a time.
2. Add schema-bound JSON prose values and source-spliced HTML text nodes through
   explicit adapters. No structured input is flattened to plain text.
3. Add a completed-unit event-stream adapter only after completed-response JSON,
   framing, backpressure, cancellation, ordering, and atomic output are qualified.
4. Add bounded SpreadsheetML prose-cell rewriting with formulas and workbook
   structure protected exactly under the
   [document transaction contract](document-transactions.md).
5. Add languages and mixed-language sets only after independent data and fidelity
   qualification.
6. Deepen LM Studio, vLLM, MLX LM, and other major local-runtime support beyond the
   explicit 0.9 status matrix. New qualifications use the same rolling native
   identity, offline-control, and conformance process; API dialect compatibility
   alone never grants support.
7. Deepen native desktop workflows without making the desktop the only path.
8. Evaluate local voice-assisted profile and document-brief acquisition as optional
   input modes after typed workflows, native accessibility, artifact licensing, and
   deletion behavior are already proven.
9. Evaluate PDF extraction and new-document export without claiming perfect source
   round trip.
10. Consider editor integrations, mobile applications, and team synchronization only
   after a separate authority, privacy, and conflict-resolution design.
11. Expand Open Knowledge Format import, export, and attested evaluation recipes only
   if exact compatibility adds value over canonical JSON without weakening privacy,
   consent, authorization, or reproducibility.

The following do not become acceptable merely because 1.0 has shipped: weakening
fidelity gates, hidden network use, silent provider fallback, detector-score
optimization, unqualified format mutation, generated-output training by default, or
a hosted web application replacing local operation.

## Continuous external change watch

Every phase and release maintains a dated watch over provider marking and retention,
watermark research, provenance standards, transparency law, local runtimes, model
artifacts, agent protocols, Rust, dependencies, security advisories, and operating
system requirements.

An external change opens a review and can invalidate or narrow support. It cannot
silently change generation, profiles, network behavior, document policy, or public
claims. Release freeze requires resolution or explicit acceptance of every material
contradiction and invalidation, exact requalification where identities changed, and
publication of remaining unknowns. The complete process is defined in
[External change watch and revalidation](external-change-watch.md).
