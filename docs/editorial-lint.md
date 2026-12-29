# Editorial lint and the anti-slop quality loop

## Purpose

Retonr includes an explainable editorial-lint layer for recurring wording and
presentation problems. The informal project shorthand may be "slop detector," but
the product contract is narrower and testable: identify concrete editorial
anti-patterns, apply the user's declared style, and report what improved.

Editorial lint does not determine whether a person or model wrote a passage. Common
phrasing is weak source evidence, and human writing can contain every pattern in this
document. The product therefore reports a lint finding, not an AI-authorship verdict.

## Separation of concerns

Retonr maintains three distinct classes of analysis:

| Class | Example | Live rewrite authority |
| --- | --- | --- |
| Fidelity and safety gate | Changed quantity, broken link, unsupported document structure | May reject a candidate |
| Editorial lint | Canned transition, repeated conclusion, excessive punctuation, vague attribution | May guide and rank candidates after hard gates pass |
| Source-signal research | Provider classifier, published statistical watermark test, authorship model | Isolated diagnostics only; never guides or ranks a live candidate |

This boundary prevents an unreliable source classifier from becoming a hidden
optimization target. Editorial quality is a legitimate product objective. A lower
watermark or source-classification score is not.

## Finding model

Every finding has:

- A stable rule ID and version
- An exact source range or document node
- A category, severity, and concise explanation
- The observed evidence, without a claim about who or what wrote it
- Applicability by language, channel, document kind, and profile
- Exclusions for protected content, quotations, citations, code, and literal data
- A proposed action: retain, review, replace, combine, split, or remove
- The policy source: built-in baseline, selected house style, or explicit user rule

Deterministic findings are labeled deterministic. Learned findings disclose the
exact artifact and calibrated scope. Model self-assessment is not presented as
confidence.

## Shipped report

A lint finding reports `rule_id` (the family), the matched phrase as `evidence`,
the zero-based `occurrence` of that phrase, a short `message`, and a `span`.
The span is the phrase: byte `start` and `end`, plus the one-based line and
byte column of `start`. Text output prints `line N col M` and escapes the
evidence. JSON includes `rule_id` and `span`. Run `retonr lint --list-rules`
(in text or JSON format) to list all 47 deterministic editorial lint rule
families offline. Single-document and comparative lint strip an optional
leading UTF-8 BOM to match `inspect` and `check` column offsets and enforce a
16,384-finding ceiling. Comparative text output prints both `introduced:` and
`retained:` findings.

Comparison identity stays `rule_id`, `evidence`, and `occurrence`. The span
locates the phrase.

Patterns that started as one corpus sentence also match a bounded variant.
The original sentence still produces its original evidence. A variant does not
add a second finding on that same span.

Dash density counts U+2014, U+2013, and the spaced hyphen pair ` -- `. Emoji
density counts a bounded set of pictograph blocks plus U+2705. It does not
count skin-tone modifiers, variation selectors, or joiners as separate marks,
and it is not the Unicode emoji property. Stacked tricolons are two or more
single-token lists of the form "word, word, and word". Contrastive reframes
match "not just", "not merely", or "not only" followed within 80 characters by
"; it is", ", but", "; but", ", it's", or ", it is". They also match a short
article phrase of the form "it's not a cache, it's" or "it is not the cache, it is".
"It is not ready, it is late" and "it is not 12, it is 14" stay unmatched.
Scene-setting also matches "in the ever-evolving" or "in an increasingly"
before "landscape", "era", "climate", or "world", and the closed lines
"in this day and age" and "as we navigate the complexities".
"The ever-evolving requirements list" stays unmatched. Empty significance
also matches "plays a critical role", and a comma-led "highlighting the
importance", "underscoring the importance", or "reflecting a broader".
", improving performance" and "is highlighting the importance" stay unmatched.
A generic close also matches "the future is bright" and "only time will tell".
The longer corpus sentence keeps its original evidence. A quoted slogan stays
unmatched. "The sky over the field is bright" and "only the time will tell"
stay unmatched. A canned transition also matches "having said that" and
"with that being said". Throat-clearing also matches "it is worth mentioning
that" and "it's worth mentioning that", including a curly apostrophe.
"It is worth mentioning the cache size" stays unmatched.
Puffery also matches "unlock the power of". The journey sentence keeps its
original collaboration evidence and also reports that shorter phrase.
"Unlock the power supply" stays unmatched. Vague attribution also matches
"experts agree that" and "it is widely believed that". "The experts agree
on the date" stays unmatched. Redundant qualifiers also match "each and
every" and "first and foremost". Throat-clearing also matches "needless to
say" and "it goes without saying". Circumlocution also matches "for all
intents and purposes". "In the event that" and "in order to" stay unmatched.
A canned transition also matches "be that as it may". Throat-clearing also
matches "it bears mentioning that". Circumlocution also matches "in spite of
the fact that" and "until such time as". "Be that as it was", "it bears
mentioning the cache size", "in spite of the delay", and "until such time"
stay unmatched. A quoted "until such time as" stays unmatched.
Circumlocution also matches "in light of the fact that" and "at the present
time". "In light of the delay" and "at the present" stay unmatched. A quoted
"in light of the fact that" stays unmatched.

A document under 1,000 words uses an absolute floor: 3 for dashes and emoji,
2 for stacked tricolons, and 1 for a contrastive reframe. A longer document
also requires a per-1,000-word rate of 3 for dashes and emoji, and 2 for
stacked tricolons and contrastive reframes. Counts below the floor stay quiet
at every length. One tricolon, and one or two dashes or emoji, stay clean. A
repeated conclusion
matches when "in conclusion", "to conclude", or "in closing" repeats an earlier
four-word sequence. The reported span is that conclusion sentence.

`crates/eval/fixtures/lint_held_out.json` is independent of the development
corpora. Every catalog family has a positive that is absent from those
fixtures, plus a clean control, a quoted control, and a near miss. Held-out
recall is 1 and the false-positive rate on those controls is 0. Those rates
are evaluation checks. They are not an authorship score, a detector score, or
an AI-likelihood.

No catalog family is intentionally exact. Disabling one rule removes that
rule's held-out positive and leaves the other positives in place. The lint
command runs the full catalog.

The model-impression corpus and the assistant-residue corpus are scored by
this catalog. Their families include sycophantic affirmation, a careful-hedge
opener, a first-person capability disclaimer, packaged takeaways, empty
both-sides framing, casual address, certainty theater, an unasked follow-up,
a meta breakdown opener, a knowledge-cutoff disclaimer, source-gap speculation,
a canned notability blurb, leftover `[Company]` and `[value]` placeholders
together, scientific-register padding, a roast aside, a bold header that
restates its label, an assistant role disclaimer, and an empty one-size-fits-all
close. `You're absolutely right` matches with `You are absolutely right`, and
`If you'd like, I can also` matches with `If you would like, I can also`,
including a curly apostrophe. A sentence-start `On the one hand` matches
with `On one hand`. `You are right that` and `I can also attach` stay
unmatched. A quoted phrase stays unmatched. Eight prose families are catalog
rules: circumlocution (`due to the fact that`, `at this point in time`),
the hedge stack `may possibly suggest`, `is a term used to describe`,
`in this section we will explore`, a label that restates itself,
`everyone knows that`, a pileup of canned disclaimers, and three anaphoric
openers such as `This means`. One canned disclaimer stays quiet. Two
anaphoric openers stay quiet. The other twelve families in
`editorial_prose_v1.json` stay annotated. They include nominalization, noun
stacks, expletive openers, participial benefits, cadence, heading inflation,
unsourced quantities beyond `Studies show`, absolute stacks, bare time words,
elegant variation, copula substitutes, and keyword echo.

## Initial rule families

The initial lint catalog should cover:

- Conversational residue such as assistant greetings, offers for further help, and
  meta-commentary about producing the answer
- Canned openings, transitions, scene-setting, and conclusions that add no claim
- Repeated thesis statements, recap paragraphs, and conclusion duplication
- Inflated sectioning, decorative headings, and unnecessary one-line fragments
- Formulaic contrast patterns and repeated rhetorical templates
- Excessive emoji, dash, exclamation, colon, bold, or parenthetical use relative to
  the selected profile and channel
- Vague attribution, anonymous authority, and unsupported confidence
- Redundant qualifiers, throat clearing, generic intensifiers, and abstract filler
- Uniform sentence or paragraph rhythm that conflicts with the user's evidence
- Phrase repetition within a document or across adjacent rewrite units
- Fabricated quotation styling or newly introduced quotation boundaries, which also
  trigger a fidelity gate

Individual words and punctuation marks are not inherently defective. Rules operate
on context, density, repetition, channel, and the user's explicit preferences. A
technical term, quotation, accessibility annotation, or intentional rhetorical
choice must not be rewritten merely because it matches a surface pattern.

## Relationship model

Some findings reinforce, exclude, precede, or form part of other findings. Retonr
will represent those relationships in a bounded, versioned editorial pattern graph
rather than a flat word ban list. The product graph contains only independently
qualified editorial rules. It does not contain model-family labels, detector scores,
watermark outcomes, or AI-authorship probabilities.

The scanner returns named findings and an activation vector, not one universal slop
score. A graph relationship earns product use only if it improves a predeclared
editorial outcome over the simpler flat-rule baseline without a material fidelity or
false-positive regression. Population excess ratios and source-style correlations
remain in a separate research graph that cannot guide live rewriting.

The detailed evidence and qualification order are recorded in the
[editorial pattern graph research decision](research/2026-08-13-editorial-pattern-graph.md)
and its [mathematical specification](research/2026-08-13-editorial-pattern-mathematics.md)
and [evaluation preregistration](research/2026-08-13-editorial-pattern-evaluation.md).

## Quality loop

1. Scan the eligible source and record its lint baseline.
2. Compile applicable user rules, profile tendencies, channel policy, and document
   brief into a versioned lint policy.
3. Give generation strategies only the findings and policies within their declared
   edit authority.
4. Run literal, structure, semantic, and other hard gates on each candidate.
5. Rescan eligible candidates with the same lint-policy version.
6. Among candidates that passed every hard gate, prefer declared-rule compliance,
   personal fit, fluency, and justified lint improvement in that order.
7. Report resolved, retained, introduced, suppressed, and uncertain findings.

A lint improvement can never compensate for a hard-gate failure. The engine does not
maximize change volume, phrase novelty, or distance from the source. When the safe
fix is uncertain, it retains the original or asks the user.

## CLI and agent contract

The reference CLI should expose:

```console
retonr lint <path|directory|-> --profile <name>
retonr lint rules --profile <name>
retonr lint explain <finding-id>
retonr check <path|-> --profile <name>
retonr rewrite <path|directory|-> --profile <name> --report <path>
```

Human output groups findings by severity and location. Versioned JSON returns stable
rule IDs, ranges, policy identity, exclusions, and proposed actions. Agent tools use
the same application service and cannot request a hidden authorship verdict or
detector-optimization mode.

## Change report

The transaction report includes:

- Source and output lint counts by stable rule ID
- Findings resolved, retained, introduced, suppressed, and uncertain
- Exact changed ranges and the policy authorizing each accepted edit
- Approximate word and character change ratios
- Profile and document-brief identities
- Hard-gate outcomes and abstentions
- Language or format strata for which no lint claim is available

The report says that a document has fewer named editorial findings. It does not say
that the document is human-written, undetectable, watermark-free, or legally exempt.

## Qualification

Each rule requires positive fixtures, context exclusions, adversarial near-matches,
and regression fixtures for every corrected defect. Rules are qualified separately
by language and channel. Release evaluation reports precision, recall where a
complete labeled set is meaningful, user acceptance of proposed fixes, introduced
finding rate, fidelity outcomes, and document-level repetition.

The strongest baseline is a transparent user-editable rule set. A learned lint rule
ships only when it improves a predeclared outcome over that baseline without a
material fidelity or false-positive regression.

Development, calibration, clean-control, and known-watermark fixtures follow the
separate [evaluation corpus contract](evaluation-corpora.md). Editorial cases never
receive human or AI authorship labels.

Offline firing-rate audits on locally held licensed human prose use
`rewrite-eval --lint-controls <MANIFEST> --controls-dir <DIR>` or
`--lint-writing-samples <LIBRARY>`, with optional `--max-rate-per-10k <RATE>`
and `--compare-lint-controls <BASELINE_REPORT>` gates. Manifests pin raw file
and slice SHA-256 digests with `redistribution: "none"`, optional provenance and
cluster metadata (`cluster_id`, `period`, `source_title`, `canonical_url`,
`retrieval_date`, `permitted_purpose`, `attribution`, `reviewer_decision`,
`slice_rule`), and emit content-free rates across all 47 catalog families with
exact 95% Poisson and Wilson/Clopper-Pearson binomial intervals, requiring at
least 100,000 words across 30 distinct clusters before reporting `"sufficient"`.
