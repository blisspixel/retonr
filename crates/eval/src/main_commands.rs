//! Command handlers and bounded I/O helpers for the `rewrite-eval` binary.

use std::{
    error::Error,
    fs::File,
    io::{self, Read, Write},
    path::Path,
    process::ExitCode,
};

use rewrite_eval::{
    LintControlsEvaluationEnvelope, LintControlsReport, MAX_BASELINE_DEFINITION_BYTES,
    MAX_CLAIM_SHADOW_CALIBRATION_BYTES, MAX_EDITORIAL_CORPUS_BYTES, MAX_EVALUATION_SUITE_BYTES,
    MAX_HYBRID_SCORECARD_BYTES, MAX_LINT_CONTROLS_REPORT_BYTES,
    MAX_LOCAL_OLLAMA_ATTESTED_PREFLIGHT_PLAN_BYTES, MAX_LOCAL_OLLAMA_BOUND_PREFLIGHT_PLAN_BYTES,
    MAX_LOCAL_OLLAMA_PREFLIGHT_PLAN_BYTES, MAX_WATERMARK_RESEARCH_BYTES,
    MAX_WRITING_SAMPLE_LIBRARY_BYTES, build_editorial_projection_report,
    build_stage_one_smoke_projection_report, compare_lint_control_reports,
    evaluate_corpus_against_linter, evaluate_lint_control_ceiling, lint_text,
    measure_writing_sample_library_lint_rates, parse_baseline_definition,
    parse_claim_shadow_calibration, parse_editorial_corpus, parse_hybrid_scorecard_plan,
    parse_judge_observation_batch, parse_lint_controls_report,
    parse_local_ollama_attested_preflight_plan, parse_local_ollama_bound_preflight_plan,
    parse_local_ollama_preflight_plan, parse_rate_per_10k_hundredths, parse_suite,
    parse_watermark_research_corpus, parse_writing_sample_library, run_attached_baseline,
    run_claim_shadow_calibration, run_hybrid_scorecard, run_local_ollama_attested_preflight,
    run_local_ollama_bound_preflight, run_local_ollama_preflight, run_meaning_check_suite,
    run_redundant_explanation_check, run_scope_check_suite, run_suite_with_concurrency,
    verify_and_measure_lint_controls,
};
use rewrite_model::ArtifactId;
use rewrite_types::{CancellationToken, Digest};

use super::Cli;

pub(super) fn run_offline_protocol_and_meaning_commands(
    cli: &Cli,
) -> Result<Option<ExitCode>, Box<dyn Error>> {
    if cli.project_smoke {
        let report = build_stage_one_smoke_projection_report()?;
        print_json(&report)?;
        return Ok(Some(if report.bit_identical_verified {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        }));
    }
    if cli.project_editorial {
        let report = build_editorial_projection_report()?;
        print_json(&report)?;
        return Ok(Some(
            if report.stage_two_editorial.bit_identical_verified
                && report.full_checked_in_editorial.bit_identical_verified
            {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            },
        ));
    }
    if cli.meaning_check {
        let report = run_meaning_check_suite(cli.workers);
        print_json(&report)?;
        return Ok(Some(if report.is_success() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        }));
    }
    if cli.scope_check {
        let report = run_scope_check_suite(cli.workers);
        print_json(&report)?;
        return Ok(Some(if report.is_success() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        }));
    }
    if cli.redundant_explanation_check {
        let report = run_redundant_explanation_check(cli.workers);
        print_json(&report)?;
        return Ok(Some(if report.is_success() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        }));
    }
    Ok(None)
}

pub(super) fn run_ollama_preflight_command(path: &Path) -> Result<ExitCode, Box<dyn Error>> {
    let input = read_bounded_bytes(path, MAX_LOCAL_OLLAMA_PREFLIGHT_PLAN_BYTES)?;
    let plan = parse_local_ollama_preflight_plan(&input)?;
    let cancellation = CancellationToken::new();
    let future = run_local_ollama_preflight(&plan, &cancellation);
    block_on_with_cancellation(future, &cancellation)
}

pub(super) fn run_ollama_attested_preflight_command(
    path: &Path,
) -> Result<ExitCode, Box<dyn Error>> {
    let input = read_bounded_bytes(path, MAX_LOCAL_OLLAMA_ATTESTED_PREFLIGHT_PLAN_BYTES)?;
    let plan = parse_local_ollama_attested_preflight_plan(&input)?;
    let cancellation = CancellationToken::new();
    let future = run_local_ollama_attested_preflight(&plan, &cancellation);
    block_on_with_cancellation(future, &cancellation)
}

pub(super) fn run_ollama_bound_preflight_command(path: &Path) -> Result<ExitCode, Box<dyn Error>> {
    let input = read_bounded_bytes(path, MAX_LOCAL_OLLAMA_BOUND_PREFLIGHT_PLAN_BYTES)?;
    let plan = parse_local_ollama_bound_preflight_plan(&input)?;
    let cancellation = CancellationToken::new();
    let future = run_local_ollama_bound_preflight(&plan, &cancellation);
    block_on_with_cancellation(future, &cancellation)
}

pub(super) fn run_corpus_commands(cli: &Cli) -> Result<Option<ExitCode>, Box<dyn Error>> {
    if let Some(path) = &cli.editorial_corpus {
        let input = read_bounded_utf8(path, MAX_EDITORIAL_CORPUS_BYTES)?;
        let corpus = parse_editorial_corpus(&input)?;
        print_json(&corpus.summary())?;
        return Ok(Some(ExitCode::SUCCESS));
    }
    if let Some(path) = &cli.writing_samples {
        let input = read_bounded_utf8(path, MAX_WRITING_SAMPLE_LIBRARY_BYTES)?;
        let library = parse_writing_sample_library(&input)?;
        print_json(&library.summary())?;
        return Ok(Some(ExitCode::SUCCESS));
    }
    if let Some(path) = &cli.watermark_research {
        let input = read_bounded_utf8(path, MAX_WATERMARK_RESEARCH_BYTES)?;
        let corpus = parse_watermark_research_corpus(&input)?;
        print_json(&corpus.summary())?;
        return Ok(Some(ExitCode::SUCCESS));
    }
    if let Some(path) = &cli.claim_shadow_calibration {
        let input = read_bounded_utf8(path, MAX_CLAIM_SHADOW_CALIBRATION_BYTES)?;
        let corpus = parse_claim_shadow_calibration(&input)?;
        let report = run_claim_shadow_calibration(&corpus);
        print_json(&report)?;
        return Ok(Some(if report.is_success() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        }));
    }
    Ok(None)
}

pub(super) fn run_lint_commands(cli: &Cli) -> Result<Option<ExitCode>, Box<dyn Error>> {
    if let Some(path) = &cli.lint_controls {
        let dir = cli
            .controls_dir
            .as_deref()
            .ok_or("--controls-dir is required with --lint-controls")?;
        let report = verify_and_measure_lint_controls(path, dir)?;
        return Ok(Some(emit_lint_controls_report(cli, report)?));
    }
    if let Some(path) = &cli.lint_writing_samples {
        let input = read_bounded_utf8(path, MAX_WRITING_SAMPLE_LIBRARY_BYTES)?;
        let library = parse_writing_sample_library(&input)?;
        let report = measure_writing_sample_library_lint_rates(&library)?;
        return Ok(Some(emit_lint_controls_report(cli, report)?));
    }
    if let Some(path) = &cli.lint_corpus {
        let input = read_bounded_utf8(path, MAX_EDITORIAL_CORPUS_BYTES)?;
        let corpus = parse_editorial_corpus(&input)?;
        let report = evaluate_corpus_against_linter(&corpus);
        print_json(&report)?;
        return Ok(Some(if report.is_success() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        }));
    }
    if let Some(path) = &cli.lint {
        let input = read_bounded_utf8(path, 64 * 1024)?;
        let findings = lint_text(&input);
        print_json(&findings)?;
        return Ok(Some(ExitCode::SUCCESS));
    }
    Ok(None)
}

pub(super) fn run_suite_and_baseline(cli: Cli) -> Result<ExitCode, Box<dyn Error>> {
    let path = cli.suite.ok_or("evaluation suite path is required")?;
    let input = read_bounded_utf8(&path, MAX_EVALUATION_SUITE_BYTES)?;
    let suite = parse_suite(&input)?;
    if let Some(definition_path) = cli.baseline {
        let definition_input = read_bounded_utf8(&definition_path, MAX_BASELINE_DEFINITION_BYTES)?;
        let definition = parse_baseline_definition(&definition_input)?;
        let requested = cli
            .artifact_id
            .as_deref()
            .map(parse_artifact_id)
            .transpose()?;
        let report = run_attached_baseline(
            &definition,
            &suite,
            cli.data_dir.as_deref(),
            requested.as_ref(),
            &CancellationToken::new(),
        )?;
        print_json(&report)?;
        return Ok(if report.is_success() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        });
    }
    let report = run_suite_with_concurrency(&suite, cli.workers);
    print_json(&report)?;
    Ok(if report.is_success() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

pub(super) fn run_requested_hybrid_scorecard(
    cli: &mut Cli,
) -> Result<Option<ExitCode>, Box<dyn Error>> {
    let Some(path) = cli.hybrid_scorecard.take() else {
        return Ok(None);
    };
    let code = run_hybrid_scorecard_command(
        &path,
        &cli.candidate_a_suite
            .take()
            .ok_or("candidate A suite path is required")?,
        &cli.candidate_b_suite
            .take()
            .ok_or("candidate B suite path is required")?,
        &cli.judge_observations
            .take()
            .ok_or("judge observation batch path is required")?,
    )?;
    Ok(Some(code))
}

fn run_hybrid_scorecard_command(
    plan_path: &Path,
    candidate_a_path: &Path,
    candidate_b_path: &Path,
    observations_path: &Path,
) -> Result<ExitCode, Box<dyn Error>> {
    let plan =
        parse_hybrid_scorecard_plan(&read_bounded_utf8(plan_path, MAX_HYBRID_SCORECARD_BYTES)?)?;
    let candidate_a = parse_suite(&read_bounded_utf8(
        candidate_a_path,
        MAX_EVALUATION_SUITE_BYTES,
    )?)?;
    let candidate_b = parse_suite(&read_bounded_utf8(
        candidate_b_path,
        MAX_EVALUATION_SUITE_BYTES,
    )?)?;
    let observations = parse_judge_observation_batch(&read_bounded_utf8(
        observations_path,
        MAX_HYBRID_SCORECARD_BYTES,
    )?)?;
    let report = run_hybrid_scorecard(&plan, &candidate_a, &candidate_b, &observations)?;
    print_json(&report)?;
    Ok(if report.hard_gates_passed() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn block_on_with_cancellation<T: serde::Serialize, E: Into<Box<dyn Error>>>(
    future: impl std::future::Future<Output = Result<T, E>>,
    cancellation: &CancellationToken,
) -> Result<ExitCode, Box<dyn Error>> {
    let signal_cancellation = cancellation.clone();
    ctrlc::try_set_handler(move || signal_cancellation.cancel())?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let report = runtime.block_on(future).map_err(Into::into)?;
    print_json(&report)?;
    Ok(ExitCode::SUCCESS)
}

fn parse_artifact_id(value: &str) -> Result<ArtifactId, Box<dyn Error>> {
    let digest = Digest::from_sha256_hex(value).map_err(|_| "invalid artifact id")?;
    Ok(ArtifactId::from_digest(digest))
}

fn emit_lint_controls_report(
    cli: &Cli,
    report: LintControlsReport,
) -> Result<ExitCode, Box<dyn Error>> {
    if cli.max_rate_per_10k.is_none() && cli.compare_lint_controls.is_none() {
        print_json(&report)?;
        return Ok(ExitCode::SUCCESS);
    }
    let ceiling_evaluation = match cli.max_rate_per_10k.as_deref() {
        Some(raw) => {
            let max_hundredths = parse_rate_per_10k_hundredths(raw)?;
            Some(evaluate_lint_control_ceiling(&report, max_hundredths))
        }
        None => None,
    };
    let baseline_comparison = match cli.compare_lint_controls.as_deref() {
        Some(baseline_path) => {
            if std::fs::symlink_metadata(baseline_path)?
                .file_type()
                .is_symlink()
            {
                return Err(format!(
                    "symlink refused in baseline report path `{}`",
                    baseline_path.display()
                )
                .into());
            }
            let baseline_json = read_bounded_utf8(baseline_path, MAX_LINT_CONTROLS_REPORT_BYTES)?;
            let baseline = parse_lint_controls_report(&baseline_json)?;
            Some(compare_lint_control_reports(&baseline, &report))
        }
        None => None,
    };
    let passed = ceiling_evaluation
        .as_ref()
        .is_none_or(|evaluation| evaluation.passed)
        && baseline_comparison
            .as_ref()
            .is_none_or(|comparison| comparison.passed);
    let envelope = LintControlsEvaluationEnvelope {
        report,
        ceiling_evaluation,
        baseline_comparison,
        passed,
    };
    print_json(&envelope)?;
    Ok(if passed {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn print_json<T: serde::Serialize>(value: &T) -> Result<(), Box<dyn Error>> {
    let mut stdout = io::stdout().lock();
    serde_json::to_writer_pretty(&mut stdout, value)?;
    writeln!(stdout)?;
    Ok(())
}

fn read_bounded_utf8(path: impl AsRef<Path>, maximum: usize) -> Result<String, Box<dyn Error>> {
    Ok(String::from_utf8(read_bounded_bytes(
        path.as_ref(),
        maximum,
    )?)?)
}

fn read_bounded_bytes(path: impl AsRef<Path>, maximum: usize) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut bytes = Vec::with_capacity(64 * 1024);
    let mut limited = File::open(path)?.take(u64::try_from(maximum)?.saturating_add(1));
    limited.read_to_end(&mut bytes)?;
    if bytes.len() > maximum {
        return Err(format!("input exceeds {maximum} bytes").into());
    }
    Ok(bytes)
}
