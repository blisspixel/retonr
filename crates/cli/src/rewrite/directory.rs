//! Model-free directory rewrite dry-run: discovery and destination mapping.

use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};

use rewrite_app::TextEncoding;
use serde::Serialize;

use super::RewriteRequest;
use crate::contract::{
    CommandName, EXIT_COMPATIBILITY, EXIT_POLICY, EXIT_USAGE, ErrorBody, ErrorCategory, ErrorCode,
    ReportFormat, SuccessEnvelope,
};
use crate::failure::RunFailure;
use crate::inspect_source::directory::{self, Discovery};
use crate::render::escape_inline_for_display;

pub(super) fn run(request: &RewriteRequest) -> Result<ExitCode, RunFailure> {
    validate_directory_invocation(request)?;
    let output_dir = request
        .directory
        .output_dir
        .as_ref()
        .ok_or_else(|| usage("directory rewrite requires --output-dir"))?;
    refuse_unsafe_output_root(&request.source, output_dir)?;
    let discovery = directory::discover(
        &request.source,
        request.directory.recursive,
        CommandName::Rewrite,
    )?;
    let plan = plan_transaction(&discovery, output_dir, request.directory.recursive)?;
    write_plan(&plan, request.format)?;
    Ok(ExitCode::SUCCESS)
}

pub(super) fn is_real_directory(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .is_ok_and(|metadata| metadata.is_dir() && !metadata.file_type().is_symlink())
}

fn validate_directory_invocation(request: &RewriteRequest) -> Result<(), RunFailure> {
    if request.directory.output_dir.is_none() {
        return Err(usage("directory rewrite requires --output-dir"));
    }
    if !request.inspection.dry_run {
        return Err(unsupported("directory rewrite is dry-run only"));
    }
    if request.output.is_some() {
        return Err(usage("directory rewrite is incompatible with --output"));
    }
    if request.in_place.requested || request.in_place.backup {
        return Err(usage("directory rewrite is incompatible with --in-place"));
    }
    if request.artifact_id.is_some() {
        return Err(usage("directory dry-run does not select an artifact"));
    }
    if request.inspection.diff {
        return Err(usage("directory dry-run does not write a document diff"));
    }
    if request.inspection.trace.is_some() {
        return Err(usage("directory dry-run does not write a rewrite trace"));
    }
    if request.raw_terminal || request.confirmed {
        return Err(usage(
            "directory dry-run is incompatible with raw-terminal output flags",
        ));
    }
    if request.data_directory.is_some() {
        return Err(usage("directory dry-run does not use a data directory"));
    }
    Ok(())
}

fn refuse_unsafe_output_root(source: &Path, output: &Path) -> Result<(), RunFailure> {
    if output.as_os_str().is_empty() {
        return Err(usage("directory rewrite requires --output-dir"));
    }
    if let Ok(metadata) = fs::symlink_metadata(output)
        && (metadata.file_type().is_symlink() || !metadata.is_dir())
    {
        return Err(usage("output-dir must be a real directory when it exists"));
    }
    let source_key = resolved_planned_path(source)?;
    let output_key = resolved_planned_path(output)?;
    if same_path(&source_key, &output_key) {
        return Err(policy(
            "output_dir_is_source",
            "output-dir cannot be the source directory",
        ));
    }
    if is_nested(&source_key, &output_key) {
        return Err(policy(
            "output_dir_inside_source",
            "output-dir cannot be inside the source directory",
        ));
    }
    if is_nested(&output_key, &source_key) {
        return Err(policy(
            "output_dir_contains_source",
            "output-dir cannot contain the source directory",
        ));
    }
    Ok(())
}

fn resolved_planned_path(path: &Path) -> Result<PathBuf, RunFailure> {
    let absolute = std::path::absolute(path).map_err(|_| operational())?;
    let mut existing = absolute;
    let mut missing = Vec::new();
    loop {
        match fs::symlink_metadata(&existing) {
            Ok(_) => {
                let mut resolved = fs::canonicalize(&existing).map_err(|_| operational())?;
                for component in missing.iter().rev() {
                    resolved.push(component);
                }
                return Ok(lexically_normal(&resolved));
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let component = existing
                    .components()
                    .next_back()
                    .ok_or_else(operational)?
                    .as_os_str()
                    .to_os_string();
                missing.push(component);
                if !existing.pop() {
                    return Err(operational());
                }
            }
            Err(_) => return Err(operational()),
        }
    }
}

fn lexically_normal(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            std::path::Component::ParentDir => {
                if matches!(
                    out.components().next_back(),
                    Some(std::path::Component::Normal(_))
                ) {
                    out.pop();
                }
            }
            std::path::Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn is_nested(parent: &Path, child: &Path) -> bool {
    let parent_components: Vec<_> = parent.components().collect();
    let child_components: Vec<_> = child.components().collect();
    child_components.len() > parent_components.len()
        && parent_components
            .iter()
            .zip(&child_components)
            .all(|(left, right)| same_component(left, right))
}

fn same_path(left: &Path, right: &Path) -> bool {
    let left_components: Vec<_> = left.components().collect();
    let right_components: Vec<_> = right.components().collect();
    left_components.len() == right_components.len()
        && left_components
            .iter()
            .zip(&right_components)
            .all(|(left, right)| same_component(left, right))
}

#[cfg(windows)]
fn same_component(left: &std::path::Component<'_>, right: &std::path::Component<'_>) -> bool {
    left.as_os_str()
        .to_string_lossy()
        .eq_ignore_ascii_case(&right.as_os_str().to_string_lossy())
}

#[cfg(not(windows))]
fn same_component(left: &std::path::Component<'_>, right: &std::path::Component<'_>) -> bool {
    left == right
}

fn plan_transaction(
    discovery: &Discovery,
    output_dir: &Path,
    recursive: bool,
) -> Result<DirectoryPlan, RunFailure> {
    let mut planned = Vec::new();
    let mut blocked = Vec::new();
    let mut skipped = discovery.skipped.clone();
    for document in &discovery.documents {
        if document.encoding != TextEncoding::Utf8 {
            skipped.push(directory::SkippedEntry {
                relative_path: Some(document.relative_path.clone()),
                reason: "unsupported_encoding",
            });
            continue;
        }
        if document.derivative == "explicit_decision_required" {
            blocked.push(MappedPath {
                source: document.relative_path.clone(),
                destination: document.relative_path.clone(),
                digest: document.digest.clone(),
                reason: Some("derivative"),
            });
            continue;
        }
        if let Some(reason) = destination_block_reason(output_dir, &document.relative_path)? {
            blocked.push(MappedPath {
                source: document.relative_path.clone(),
                destination: document.relative_path.clone(),
                digest: document.digest.clone(),
                reason: Some(reason),
            });
            continue;
        }
        planned.push(MappedPath {
            source: document.relative_path.clone(),
            destination: document.relative_path.clone(),
            digest: document.digest.clone(),
            reason: None,
        });
    }
    skipped.sort_by(|left, right| left.relative_path.cmp(&right.relative_path));
    planned.sort_by(|left, right| left.source.cmp(&right.source));
    blocked.sort_by(|left, right| left.source.cmp(&right.source));
    Ok(DirectoryPlan {
        scope: "directory",
        mode: "dry_run",
        recursion: if recursive { "bounded" } else { "none" },
        links: "not_followed",
        collision_policy: "refuse",
        planned_count: planned.len().to_string(),
        blocked_count: blocked.len().to_string(),
        skipped_count: skipped.len().to_string(),
        planned,
        blocked,
        skipped,
    })
}

fn destination_block_reason(
    output_dir: &Path,
    relative_path: &str,
) -> Result<Option<&'static str>, RunFailure> {
    let parts: Vec<_> = Path::new(relative_path)
        .components()
        .filter_map(|component| match component {
            std::path::Component::Normal(part) => Some(part),
            _ => None,
        })
        .collect();
    let mut current = output_dir.to_path_buf();
    for (index, part) in parts.iter().enumerate() {
        let is_last = index + 1 == parts.len();
        current.push(part);
        match fs::symlink_metadata(&current) {
            Ok(metadata) if is_last => {
                return Ok(Some(if metadata.file_type().is_symlink() {
                    "symlink"
                } else {
                    "collision"
                }));
            }
            Ok(metadata) => {
                if metadata.file_type().is_symlink() {
                    return Ok(Some("symlink"));
                }
                if !metadata.is_dir() {
                    return Ok(Some("collision"));
                }
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(operational()),
        }
    }
    Ok(None)
}

fn write_plan(plan: &DirectoryPlan, format: ReportFormat) -> Result<(), RunFailure> {
    let bytes = match format {
        ReportFormat::Json => {
            let mut bytes = crate::render::to_safe_pretty_json(&SuccessEnvelope::new(
                CommandName::Rewrite,
                plan,
            ))
            .map_err(|_| operational())?;
            bytes.push(b'\n');
            bytes
        }
        ReportFormat::Text => plan.text().into_bytes(),
    };
    let mut stdout = io::stdout().lock();
    stdout
        .write_all(&bytes)
        .and_then(|()| stdout.flush())
        .map_err(|_| operational())
}

fn usage(message: &'static str) -> RunFailure {
    RunFailure {
        command: CommandName::Rewrite,
        body: ErrorBody::new(ErrorCategory::Usage, ErrorCode::InvalidInvocation, false),
        exit_code: ExitCode::from(EXIT_USAGE),
        message,
    }
}

fn policy(reason: &'static str, message: &'static str) -> RunFailure {
    RunFailure {
        command: CommandName::Rewrite,
        body: ErrorBody::new(ErrorCategory::Policy, ErrorCode::PolicyRefusal, false)
            .with_reason(reason),
        exit_code: ExitCode::from(EXIT_POLICY),
        message,
    }
}

fn unsupported(message: &'static str) -> RunFailure {
    RunFailure {
        command: CommandName::Rewrite,
        body: ErrorBody::new(ErrorCategory::Compatibility, ErrorCode::Unsupported, false),
        exit_code: ExitCode::from(EXIT_COMPATIBILITY),
        message,
    }
}

fn operational() -> RunFailure {
    RunFailure::operational(CommandName::Rewrite)
}

#[derive(Serialize)]
struct MappedPath {
    source: String,
    destination: String,
    digest: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<&'static str>,
}

#[derive(Serialize)]
struct DirectoryPlan {
    scope: &'static str,
    mode: &'static str,
    recursion: &'static str,
    links: &'static str,
    collision_policy: &'static str,
    planned_count: String,
    blocked_count: String,
    skipped_count: String,
    planned: Vec<MappedPath>,
    blocked: Vec<MappedPath>,
    skipped: Vec<directory::SkippedEntry>,
}

impl DirectoryPlan {
    fn text(&self) -> String {
        let mut lines = vec![
            format!("scope: {}", self.scope),
            format!("mode: {}", self.mode),
            format!("recursion: {}", self.recursion),
            format!("links: {}", self.links),
            format!("collision_policy: {}", self.collision_policy),
            format!("planned: {}", self.planned_count),
            format!("blocked: {}", self.blocked_count),
            format!("skipped: {}", self.skipped_count),
        ];
        for item in &self.planned {
            lines.push(format!(
                "planned {} destination={}",
                escape_inline_for_display(&item.source),
                escape_inline_for_display(&item.destination)
            ));
        }
        for item in &self.blocked {
            let reason = item.reason.unwrap_or("blocked");
            lines.push(format!(
                "blocked {} reason={reason}",
                escape_inline_for_display(&item.source)
            ));
        }
        for skipped in &self.skipped {
            match &skipped.relative_path {
                Some(name) => lines.push(format!(
                    "skipped {} reason={}",
                    escape_inline_for_display(name),
                    skipped.reason
                )),
                None => lines.push(format!("skipped reason={}", skipped.reason)),
            }
        }
        lines.push(String::new());
        lines.join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn nested_output_root_is_refused() {
        let root = tempdir().expect("temporary directory");
        let source = root.path().join("docs");
        fs::create_dir(&source).expect("create source");
        let nested = source.join("out");
        let failure = refuse_unsafe_output_root(&source, &nested).expect_err("nested");
        assert_eq!(failure.exit_code, ExitCode::from(EXIT_POLICY));
    }

    #[test]
    fn identical_roots_are_refused() {
        let root = tempdir().expect("temporary directory");
        let source = root.path().join("docs");
        fs::create_dir(&source).expect("create source");
        let failure = refuse_unsafe_output_root(&source, &source).expect_err("same");
        assert_eq!(failure.exit_code, ExitCode::from(EXIT_POLICY));
    }

    #[test]
    fn sibling_output_root_is_accepted() {
        let root = tempdir().expect("temporary directory");
        let source = root.path().join("docs");
        fs::create_dir(&source).expect("create source");
        let output = root.path().join("rewritten");
        refuse_unsafe_output_root(&source, &output).expect("sibling");
    }

    #[test]
    fn lexical_normalization_cannot_climb_above_a_root() {
        let root = std::path::absolute(Path::new(".")).expect("absolute current directory");
        let root = root.ancestors().last().expect("filesystem root");
        assert_eq!(
            lexically_normal(&root.join("..").join("output")),
            root.join("output")
        );
    }

    #[cfg(windows)]
    #[test]
    fn windows_path_comparison_is_ascii_case_insensitive() {
        assert!(same_path(Path::new(r"C:\Docs"), Path::new(r"c:\docs")));
        assert!(is_nested(
            Path::new(r"C:\Docs"),
            Path::new(r"c:\docs\output")
        ));
    }
}
