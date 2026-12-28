//! Private command-line interface for deterministic candidate validation.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

use std::{
    ffi::OsString,
    io::{self, Write},
    process::ExitCode,
};

use clap::{CommandFactory, Parser, error::ErrorKind};
use rewrite_types::CancellationToken;

use crate::args::{Cli, Command};
use crate::contract::{CommandName, ErrorEnvelope, ReportFormat, SuccessEnvelope};
use crate::failure::RunFailure;

mod active_generation;
mod args;

mod check;
mod completions;
pub mod contract;
mod doctor;
mod edit_level;
pub use edit_level::EditLevelArg;
mod failure;
mod file_input;
mod identity;
mod inspect_source;
mod links;
mod lint;
mod man;
mod model;
mod presentation;
mod render;
mod rewrite;
mod tui;
mod usage;
mod version;

fn main() -> ExitCode {
    let arguments: Vec<OsString> = std::env::args_os().collect();
    let cli = match Cli::try_parse_from(&arguments) {
        Ok(cli) => cli,
        Err(error)
            if matches!(
                error.kind(),
                ErrorKind::DisplayHelp | ErrorKind::DisplayVersion
            ) =>
        {
            return if error.print().is_ok() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            };
        }
        Err(error) => {
            let format = requested_format(&arguments);
            let parsed = usage::from_clap(&arguments, &error);
            if write_parse_failure(&parsed, format).is_err() {
                return ExitCode::FAILURE;
            }
            return parsed.failure.exit_code;
        }
    };
    match run(cli) {
        Ok(code) => code,
        Err((error, format)) => {
            if write_failure(&error, format).is_err() {
                return ExitCode::FAILURE;
            }
            error.exit_code
        }
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "each command arm owns its clap-derived request"
)]
fn run(cli: Cli) -> Result<ExitCode, (RunFailure, ReportFormat)> {
    let format = ReportFormat::from_invocation(cli.format);
    let color = cli.color;
    let verbose = cli.verbose;
    match cli.command {
        Command::Tui(request) => tui::run(&request, cli.format).map_err(|error| (error, format)),
        Command::Rewrite {
            source,
            clipboard,
            copy_output,
            output,
            in_place,
            backup,
            artifact_id,
            protected_terms,
            fail_on_abstain,
            raw_terminal,
            yes,
            diff,
            diff_context,
            dry_run,
            trace,
            recursive,
            output_dir,
        } => {
            if clipboard || copy_output {
                return Err((RunFailure::rewrite_clipboard_unavailable(), format));
            }
            let Some(source) = source else {
                return Err((RunFailure::usage_for(CommandName::Rewrite), format));
            };
            rewrite::run(&rewrite::RewriteRequest {
                source,
                output,
                in_place: check::replace::InPlaceFlags {
                    requested: in_place,
                    backup,
                },
                data_directory: cli.data_dir,
                artifact_id,
                protected_terms,
                fail_on_abstain,
                raw_terminal,
                confirmed: yes,
                inspection: check::CheckInspection {
                    diff,
                    diff_context: diff_context
                        .map_or(check::inspect::DiffContext::Full, Into::into),
                    dry_run,
                    trace,
                },
                directory: rewrite::DirectoryFlags {
                    recursive,
                    output_dir,
                },
                format,
                report: check::HumanReport { verbose, color },
            })
            .map_err(|error| (error, format))
        }
        Command::Check {
            source,
            candidate,
            recursive,
            protected_terms,
            fail_on_abstain,
            output,
            in_place,
            backup,
            raw_terminal,
            yes,
            diff,
            diff_context,
            dry_run,
            trace,
            receipt,
            edit_level,
            max_chars,
            min_chars,
            max_expansion_pct,
            max_lines,
            preserve_line_count,
            max_change_pct,
            style_samples,
        } => {
            let character_budget =
                if max_chars.is_some() || min_chars.is_some() || max_expansion_pct.is_some() {
                    Some(rewrite_types::CharacterBudget {
                        min_characters: min_chars,
                        max_characters: max_chars,
                        max_expansion_percent: max_expansion_pct,
                    })
                } else {
                    None
                };
            let line_budget = if max_lines.is_some() || preserve_line_count {
                Some(rewrite_types::LineBudget {
                    max_lines,
                    preserve_line_count,
                })
            } else {
                None
            };
            let layout = if character_budget.is_some() || line_budget.is_some() {
                Some(rewrite_types::LayoutConstraints {
                    character_budget,
                    line_budget,
                })
            } else {
                None
            };
            check::run(
                &check::CheckRequest {
                    source,
                    candidate,
                    traversal: if recursive {
                        check::CheckTraversal::Recursive
                    } else {
                        check::CheckTraversal::Flat
                    },
                    protected_terms,
                    fail_on_abstain,
                    output,
                    in_place: check::replace::InPlaceFlags {
                        requested: in_place,
                        backup,
                    },
                    raw_terminal,
                    confirmed: yes,
                    inspection: check::CheckInspection {
                        diff,
                        diff_context: diff_context
                            .map_or(check::inspect::DiffContext::Full, Into::into),
                        dry_run,
                        trace,
                    },
                    layout,
                    edit_level: edit_level.map(Into::into),
                    max_change_percent: max_change_pct,
                    style_sample_paths: style_samples,
                    receipt,
                    report: check::HumanReport { verbose, color },
                },
                format,
            )
            .map_err(|error| (error, format))
        }
        Command::Inspect {
            source,
            recursive,
            locate,
            decode_tags,
        } => {
            let (command, output, exit_code) = inspect_source::run(
                &source,
                &inspect_source::InspectOptions {
                    recursive,
                    locate,
                    decode_tags,
                },
            )
            .map_err(|error| (error, format))?;
            write_model_report(command, &output, format)
                .map_err(|_| (RunFailure::operational(command), format))?;
            Ok(exit_code)
        }
        Command::Links { action } => links::run(&action, format).map_err(|error| (error, format)),
        Command::Model { command } => {
            let command_name = command.name();
            let cancellation = CancellationToken::new();
            let signal_cancellation = cancellation.clone();
            ctrlc::try_set_handler(move || signal_cancellation.cancel())
                .map_err(|_| (RunFailure::operational(command_name), format))?;
            let success = model::run(command, cli.data_dir, &cancellation)
                .map_err(|error| (RunFailure::from_model(error), format))?;
            write_model_report(command_name, &success.output, format)
                .map_err(|_| (RunFailure::operational(command_name), format))?;
            Ok(success.exit_code)
        }
        Command::Version => {
            let (command, output, exit_code) = version::run();
            write_model_report(command, &output, format)
                .map_err(|_| (RunFailure::operational(command), format))?;
            Ok(exit_code)
        }
        Command::Doctor => {
            let (command, output, exit_code) =
                doctor::run(cli.data_dir).map_err(|error| (error, format))?;
            write_model_report(command, &output, format)
                .map_err(|_| (RunFailure::operational(command), format))?;
            Ok(exit_code)
        }
        Command::Completions { shell } => {
            let mut command = Cli::command();
            let (command_name, output) = completions::run(shell, &mut command);
            write_model_report(command_name, &output, format)
                .map_err(|_| (RunFailure::operational(command_name), format))?;
            Ok(ExitCode::SUCCESS)
        }
        Command::Man => {
            let command = Cli::command();
            let (command_name, output) = man::run(&command).map_err(|error| (error, format))?;
            write_model_report(command_name, &output, format)
                .map_err(|_| (RunFailure::operational(command_name), format))?;
            Ok(ExitCode::SUCCESS)
        }
        Command::Lint {
            source,
            list_rules,
            recursive,
            candidate,
            fail_on_findings,
            fix_dry_run,
            output,
        } => {
            let action = if list_rules {
                if source.is_some()
                    || recursive
                    || candidate.is_some()
                    || fail_on_findings
                    || fix_dry_run
                    || output.is_some()
                {
                    return Err((
                        RunFailure::usage_with(
                            CommandName::Lint,
                            "--list-rules cannot be combined with input paths or lint flags",
                        ),
                        format,
                    ));
                }
                lint::LintAction::ListRules
            } else if fix_dry_run {
                lint::LintAction::FixDryRun { output }
            } else {
                lint::LintAction::Inspect
            };
            lint::run(
                &lint::LintRequest {
                    source,
                    action,
                    recursive,
                    candidate,
                    fail_on_findings,
                    color,
                },
                format,
            )
            .map_err(|error| (error, format))
        }
    }
}

fn write_model_report(
    command: CommandName,
    output: &model::ModelOutput,
    format: ReportFormat,
) -> io::Result<()> {
    let bytes = match format {
        ReportFormat::Json => {
            let mut bytes =
                render::to_safe_pretty_json(&SuccessEnvelope::new(command, &output.value))
                    .map_err(io::Error::other)?;
            bytes.push(b'\n');
            bytes
        }
        ReportFormat::Text => {
            if command == CommandName::Inspect {
                presentation::wrap(
                    &output.text,
                    presentation::terminal_width(presentation::stdout_is_terminal()),
                )
                .into_bytes()
            } else {
                output.text.as_bytes().to_vec()
            }
        }
    };
    io::stdout().lock().write_all(&bytes)
}

fn write_failure(error: &RunFailure, format: ReportFormat) -> io::Result<()> {
    let bytes = match format {
        ReportFormat::Json => {
            let mut bytes =
                render::to_safe_pretty_json(&ErrorEnvelope::new(error.command, error.body.clone()))
                    .map_err(io::Error::other)?;
            bytes.push(b'\n');
            bytes
        }
        ReportFormat::Text => {
            let line = match error.body.diagnostic() {
                Some(diagnostic) => format!("error: {}: {diagnostic}\n", error.message),
                None => format!("error: {}\n", error.message),
            };
            line.into_bytes()
        }
    };
    io::stderr().lock().write_all(&bytes)
}

fn requested_format(arguments: &[OsString]) -> ReportFormat {
    let mut values = arguments.iter().skip(1).filter_map(|value| value.to_str());
    while let Some(value) = values.next() {
        if value == "--" {
            break;
        }
        if matches!(
            value,
            "--color"
                | "-D"
                | "--data-dir"
                | "--protect"
                | "-o"
                | "--output"
                | "--diff-context"
                | "--trace"
                | "--receipt"
                | "--edit-level"
                | "--max-chars"
                | "--min-chars"
                | "--max-expansion-pct"
                | "--max-lines"
                | "--max-change-pct"
                | "--style-sample"
                | "--candidate"
                | "--artifact-id"
                | "--artifact"
                | "--output-dir"
                | "--host"
                | "--path-prefix"
                | "--document"
        ) {
            let _ = values.next();
            continue;
        }
        if value == "--format" || value == "-f" {
            return match values.next() {
                Some("json") => ReportFormat::Json,
                Some("text") => ReportFormat::Text,
                _ => env_format().unwrap_or(ReportFormat::Text),
            };
        }
        if value == "--format=text" || value == "-f=text" || value == "-ftext" {
            return ReportFormat::Text;
        }
        if value == "--format=json" || value == "-f=json" || value == "-fjson" {
            return ReportFormat::Json;
        }
    }
    env_format().unwrap_or(ReportFormat::Text)
}

fn env_format() -> Option<ReportFormat> {
    match std::env::var("RETONR_FORMAT").ok().as_deref() {
        Some("json") => Some(ReportFormat::Json),
        Some("text") => Some(ReportFormat::Text),
        _ => None,
    }
}

fn write_parse_failure(parsed: &usage::ParseFailure, format: ReportFormat) -> io::Result<()> {
    if format == ReportFormat::Json {
        return write_failure(&parsed.failure, format);
    }
    let mut line = format!(
        "error: {}\nusage: {}\nmore: {}\n",
        parsed.message, parsed.usage, parsed.more
    );
    if render::contains_multiline_terminal_effect(&line) {
        "error: command input is invalid\nusage: retonr --help\nmore: retonr --help\n"
            .clone_into(&mut line);
    }
    io::stderr().lock().write_all(line.as_bytes())
}
