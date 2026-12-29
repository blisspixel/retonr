//! Command-line runner for deterministic suites, hybrid scorecards, baselines,
//! corpora, offline protocol projections, and adversarial meaning checks.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

use std::{
    error::Error,
    io::{self, Write},
    path::PathBuf,
    process::ExitCode,
};

use clap::Parser;
use rewrite_eval::DEFAULT_EVALUATION_WORKER_CAP;

mod main_commands;

use main_commands::{
    run_corpus_commands, run_lint_commands, run_offline_protocol_and_meaning_commands,
    run_ollama_attested_preflight_command, run_ollama_bound_preflight_command,
    run_ollama_preflight_command, run_requested_hybrid_scorecard, run_suite_and_baseline,
};

/// Runs versioned fidelity, scorecard, baseline, calibration, projection, or corpus operations.
#[derive(Debug, Parser)]
#[command(name = "rewrite-eval", version, about)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "clap derives independent mutually-exclusive boolean mode flags"
)]
struct Cli {
    /// JSON evaluation suite.
    #[arg(
        value_name = "SUITE",
        required_unless_present_any = [
            "editorial_corpus",
            "writing_samples",
            "watermark_research",
            "claim_shadow_calibration",
            "hybrid_scorecard",
            "ollama_preflight",
            "ollama_attested_preflight",
            "ollama_bound_preflight",
            "lint_corpus",
            "lint_controls",
            "lint_writing_samples",
            "lint",
            "project_smoke",
            "project_editorial",
            "meaning_check",
            "scope_check",
            "redundant_explanation_check"
        ],
        conflicts_with_all = [
            "editorial_corpus",
            "writing_samples",
            "watermark_research",
            "claim_shadow_calibration",
            "hybrid_scorecard",
            "ollama_preflight",
            "ollama_attested_preflight",
            "ollama_bound_preflight",
            "lint_corpus",
            "lint_controls",
            "lint_writing_samples",
            "lint",
            "project_smoke",
            "project_editorial",
            "meaning_check",
            "scope_check",
            "redundant_explanation_check"
        ]
    )]
    suite: Option<PathBuf>,
    /// Project the Stage 1 smoke suite offline (zero network) and verify bit-identity.
    #[arg(
        long,
        conflicts_with_all = [
            "suite",
            "baseline",
            "editorial_corpus",
            "writing_samples",
            "watermark_research",
            "claim_shadow_calibration",
            "hybrid_scorecard",
            "ollama_preflight",
            "ollama_attested_preflight",
            "ollama_bound_preflight",
            "lint_corpus",
            "lint",
            "project_editorial",
            "meaning_check",
            "data_dir",
            "artifact_id"
        ]
    )]
    project_smoke: bool,
    /// Project the Stage 2 and full checked-in editorial suites offline (zero network).
    #[arg(
        long,
        conflicts_with_all = [
            "suite",
            "baseline",
            "editorial_corpus",
            "writing_samples",
            "watermark_research",
            "claim_shadow_calibration",
            "hybrid_scorecard",
            "ollama_preflight",
            "ollama_attested_preflight",
            "ollama_bound_preflight",
            "lint_corpus",
            "lint",
            "project_smoke",
            "meaning_check",
            "data_dir",
            "artifact_id"
        ]
    )]
    project_editorial: bool,
    /// Run the pinned offline Issue #134 adversarial meaning-check suite.
    #[arg(
        long,
        conflicts_with_all = [
            "suite",
            "baseline",
            "editorial_corpus",
            "writing_samples",
            "watermark_research",
            "claim_shadow_calibration",
            "hybrid_scorecard",
            "ollama_preflight",
            "ollama_attested_preflight",
            "ollama_bound_preflight",
            "lint_corpus",
            "lint",
            "project_smoke",
            "project_editorial",
            "scope_check",
            "data_dir",
            "artifact_id"
        ]
    )]
    meaning_check: bool,
    /// Run the pinned offline Issue #202 counterfactual scope-check suite.
    #[arg(
        long,
        conflicts_with_all = [
            "suite",
            "baseline",
            "editorial_corpus",
            "writing_samples",
            "watermark_research",
            "claim_shadow_calibration",
            "hybrid_scorecard",
            "ollama_preflight",
            "ollama_attested_preflight",
            "ollama_bound_preflight",
            "lint_corpus",
            "lint",
            "lint_controls",
            "lint_writing_samples",
            "project_smoke",
            "project_editorial",
            "meaning_check",
            "redundant_explanation_check",
            "data_dir",
            "artifact_id"
        ]
    )]
    scope_check: bool,
    /// Run the pinned offline Issue #195 redundant-explanation editorial review suite.
    #[arg(
        long,
        conflicts_with_all = [
            "suite",
            "baseline",
            "editorial_corpus",
            "writing_samples",
            "watermark_research",
            "claim_shadow_calibration",
            "hybrid_scorecard",
            "ollama_preflight",
            "ollama_attested_preflight",
            "ollama_bound_preflight",
            "lint_corpus",
            "lint",
            "lint_controls",
            "lint_writing_samples",
            "project_smoke",
            "project_editorial",
            "meaning_check",
            "scope_check",
            "data_dir",
            "artifact_id"
        ]
    )]
    redundant_explanation_check: bool,
    /// Run a bound deterministic and structured-observation hybrid scorecard.
    #[arg(
        long,
        value_name = "PLAN",
        requires_all = [
            "candidate_a_suite",
            "candidate_b_suite",
            "judge_observations"
        ],
        conflicts_with_all = [
            "suite",
            "baseline",
            "editorial_corpus",
            "writing_samples",
            "watermark_research",
            "claim_shadow_calibration",
            "ollama_preflight",
            "ollama_attested_preflight",
            "ollama_bound_preflight",
            "data_dir",
            "artifact_id"
        ]
    )]
    hybrid_scorecard: Option<PathBuf>,
    /// Exact deterministic suite for candidate A.
    #[arg(long, value_name = "SUITE", requires = "hybrid_scorecard")]
    candidate_a_suite: Option<PathBuf>,
    /// Exact deterministic suite for candidate B.
    #[arg(long, value_name = "SUITE", requires = "hybrid_scorecard")]
    candidate_b_suite: Option<PathBuf>,
    /// Caller-declared, exact-plan-bound structured judge observation batch.
    #[arg(long, value_name = "BATCH", requires = "hybrid_scorecard")]
    judge_observations: Option<PathBuf>,
    /// Run a versioned offline baseline definition against SUITE.
    #[arg(
        long,
        value_name = "DEFINITION",
        conflicts_with_all = [
            "editorial_corpus",
            "writing_samples",
            "watermark_research",
            "claim_shadow_calibration",
            "hybrid_scorecard",
            "ollama_attested_preflight",
            "ollama_bound_preflight"
        ]
    )]
    baseline: Option<PathBuf>,
    /// Validate a synthetic editorial-quality corpus instead of running a suite.
    #[arg(
        long,
        value_name = "CORPUS",
        conflicts_with_all = [
            "suite",
            "writing_samples",
            "watermark_research",
            "claim_shadow_calibration",
            "baseline",
            "hybrid_scorecard",
            "ollama_attested_preflight",
            "ollama_bound_preflight",
            "lint_corpus",
            "lint"
        ]
    )]
    editorial_corpus: Option<PathBuf>,
    /// Validate a writing-sample library.
    #[arg(
        long,
        value_name = "LIBRARY",
        conflicts_with_all = [
            "suite",
            "editorial_corpus",
            "watermark_research",
            "claim_shadow_calibration",
            "baseline",
            "hybrid_scorecard",
            "ollama_attested_preflight",
            "ollama_bound_preflight"
        ]
    )]
    writing_samples: Option<PathBuf>,
    /// Validate a research-only watermark refusal corpus.
    #[arg(
        long,
        value_name = "CORPUS",
        conflicts_with_all = [
            "suite",
            "editorial_corpus",
            "writing_samples",
            "claim_shadow_calibration",
            "baseline",
            "hybrid_scorecard",
            "ollama_attested_preflight",
            "ollama_bound_preflight"
        ]
    )]
    watermark_research: Option<PathBuf>,
    /// Run an independent claim-shadow calibration corpus.
    #[arg(
        long,
        value_name = "CORPUS",
        conflicts_with_all = [
            "suite",
            "editorial_corpus",
            "writing_samples",
            "baseline",
            "hybrid_scorecard",
            "ollama_attested_preflight",
            "ollama_bound_preflight"
        ]
    )]
    claim_shadow_calibration: Option<PathBuf>,
    /// Run one versioned read-only Ollama preflight without generation.
    #[arg(
        long,
        value_name = "PLAN",
        conflicts_with_all = [
            "suite",
            "editorial_corpus",
            "writing_samples",
            "watermark_research",
            "claim_shadow_calibration",
            "baseline",
            "hybrid_scorecard",
            "ollama_attested_preflight",
            "ollama_bound_preflight",
            "data_dir",
            "artifact_id"
        ]
    )]
    ollama_preflight: Option<PathBuf>,
    /// Run one native listener-owner witness around read-only Ollama preflight.
    #[arg(
        long,
        value_name = "PLAN",
        conflicts_with_all = [
            "suite",
            "editorial_corpus",
            "writing_samples",
            "watermark_research",
            "claim_shadow_calibration",
            "baseline",
            "hybrid_scorecard",
            "ollama_preflight",
            "ollama_bound_preflight",
            "data_dir",
            "artifact_id"
        ]
    )]
    ollama_attested_preflight: Option<PathBuf>,
    /// Run one retained-connection Ollama preflight with native attribution.
    #[arg(
        long,
        value_name = "PLAN",
        conflicts_with_all = [
            "suite",
            "editorial_corpus",
            "writing_samples",
            "watermark_research",
            "claim_shadow_calibration",
            "baseline",
            "hybrid_scorecard",
            "ollama_preflight",
            "ollama_attested_preflight",
            "data_dir",
            "artifact_id"
        ]
    )]
    ollama_bound_preflight: Option<PathBuf>,
    /// Explicit repository root used to attach recovered fake-backend conformance.
    #[arg(long, value_name = "DIRECTORY")]
    data_dir: Option<PathBuf>,
    /// Exact installed artifact that must match the active generation binding.
    #[arg(long, value_name = "ARTIFACT_ID", requires = "data_dir")]
    artifact_id: Option<String>,
    /// Evaluate the deterministic anti-slop linter against an editorial corpus.
    #[arg(
        long,
        value_name = "CORPUS",
        conflicts_with_all = [
            "suite",
            "editorial_corpus",
            "writing_samples",
            "watermark_research",
            "claim_shadow_calibration",
            "baseline",
            "hybrid_scorecard",
            "ollama_preflight",
            "ollama_attested_preflight",
            "ollama_bound_preflight",
            "lint"
        ]
    )]
    lint_corpus: Option<PathBuf>,
    /// Lint a plain-text document for editorial patterns and anti-slop defects.
    #[arg(
        long,
        value_name = "FILE",
        conflicts_with_all = [
            "suite",
            "editorial_corpus",
            "writing_samples",
            "watermark_research",
            "claim_shadow_calibration",
            "baseline",
            "hybrid_scorecard",
            "ollama_preflight",
            "ollama_attested_preflight",
            "ollama_bound_preflight",
            "lint_corpus",
            "lint_controls",
            "lint_writing_samples"
        ]
    )]
    lint: Option<PathBuf>,
    /// Verify offline SHA-256 lint control files under --controls-dir and report firing rates.
    #[arg(
        long,
        value_name = "MANIFEST",
        requires = "controls_dir",
        conflicts_with_all = [
            "suite",
            "editorial_corpus",
            "writing_samples",
            "watermark_research",
            "claim_shadow_calibration",
            "baseline",
            "hybrid_scorecard",
            "ollama_preflight",
            "ollama_attested_preflight",
            "ollama_bound_preflight",
            "lint_corpus",
            "lint",
            "lint_writing_samples",
            "project_smoke",
            "project_editorial",
            "meaning_check"
        ]
    )]
    lint_controls: Option<PathBuf>,
    /// Local directory holding raw non-redistributed control files referenced by --lint-controls.
    #[arg(long, value_name = "DIR", requires = "lint_controls")]
    controls_dir: Option<PathBuf>,
    /// Measure lint firing rates across a checked-in `WritingSampleLibrary` without emitting prose.
    #[arg(
        long,
        value_name = "LIBRARY",
        conflicts_with_all = [
            "suite",
            "editorial_corpus",
            "writing_samples",
            "watermark_research",
            "claim_shadow_calibration",
            "baseline",
            "hybrid_scorecard",
            "ollama_preflight",
            "ollama_attested_preflight",
            "ollama_bound_preflight",
            "lint_corpus",
            "lint",
            "lint_controls",
            "project_smoke",
            "project_editorial",
            "meaning_check"
        ]
    )]
    lint_writing_samples: Option<PathBuf>,
    /// Optional predeclared firing-rate ceiling per 10,000 words for lint control evaluation.
    #[arg(long, value_name = "RATE")]
    max_rate_per_10k: Option<String>,
    /// Optional saved hash-only baseline report JSON for per-family regression comparison.
    #[arg(long, value_name = "BASELINE_REPORT")]
    compare_lint_controls: Option<PathBuf>,
    /// Bounded evaluation worker thread count.
    #[arg(long, value_name = "COUNT", default_value_t = DEFAULT_EVALUATION_WORKER_CAP)]
    workers: usize,
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(code) => code,
        Err(error) => {
            let mut stderr = io::stderr().lock();
            if writeln!(stderr, "error: {error}").is_err() {
                return ExitCode::FAILURE;
            }
            ExitCode::FAILURE
        }
    }
}

fn run(mut cli: Cli) -> Result<ExitCode, Box<dyn Error>> {
    if (cli.max_rate_per_10k.is_some() || cli.compare_lint_controls.is_some())
        && cli.lint_controls.is_none()
        && cli.lint_writing_samples.is_none()
    {
        return Err(
            "--max-rate-per-10k and --compare-lint-controls require --lint-controls or --lint-writing-samples"
                .into(),
        );
    }
    if let Some(code) = run_offline_protocol_and_meaning_commands(&cli)? {
        return Ok(code);
    }
    if let Some(code) = run_requested_hybrid_scorecard(&mut cli)? {
        return Ok(code);
    }
    if let Some(path) = &cli.ollama_bound_preflight {
        return run_ollama_bound_preflight_command(path);
    }
    if let Some(path) = &cli.ollama_attested_preflight {
        return run_ollama_attested_preflight_command(path);
    }
    if let Some(path) = &cli.ollama_preflight {
        return run_ollama_preflight_command(path);
    }
    if let Some(code) = run_corpus_commands(&cli)? {
        return Ok(code);
    }
    if let Some(code) = run_lint_commands(&cli)? {
        return Ok(code);
    }
    run_suite_and_baseline(cli)
}
