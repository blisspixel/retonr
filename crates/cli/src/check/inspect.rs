//! Escaped inspection views for model-free candidate checks.

use std::{
    fs::OpenOptions,
    io::{self, Write},
    path::Path,
};

use rewrite_types::RewriteRecord;
use serde::Serialize;

use super::ReportTarget;
use crate::{
    contract::{CommandName, SuccessEnvelope},
    failure::RunFailure,
    render::escape_for_display,
};

pub(crate) mod excerpt;
pub(crate) use excerpt::DiffContext;

const RESYNC_WINDOW: usize = 32;

/// One escaped linear change between source and accepted output.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub(crate) struct DiffHunk {
    kind: &'static str,
    source_line: String,
    output_line: String,
    source: String,
    output: String,
}

/// Escaped linear comparison of source bytes and accepted output bytes.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub(crate) struct SafeDiff {
    changed: bool,
    hunks: Vec<DiffHunk>,
    #[serde(skip)]
    raw_hunks: Vec<excerpt::RawHunk>,
}

impl SafeDiff {
    pub(crate) fn compare(source: &[u8], output: &[u8]) -> Self {
        if source == output {
            return Self {
                changed: false,
                hunks: Vec::new(),
                raw_hunks: Vec::new(),
            };
        }
        let source_lines = split_display_lines(source);
        let output_lines = split_display_lines(output);
        let (hunks, raw_hunks) = greedy_line_hunks(&source_lines, &output_lines);
        Self {
            changed: true,
            hunks,
            raw_hunks,
        }
    }

    pub(crate) fn render_text(&self) -> String {
        self.render_text_with_context(DiffContext::Full)
    }

    pub(crate) fn render_text_with_context(&self, context: DiffContext) -> String {
        self.excerpt_view(context).render_text()
    }

    pub(crate) fn render_text_with_context_and_color(
        &self,
        context: DiffContext,
        color: bool,
    ) -> String {
        self.excerpt_view(context).render_text_with_color(color)
    }

    pub(crate) fn excerpt_view(&self, context: DiffContext) -> excerpt::ExcerptView {
        excerpt::ExcerptView::build(self.changed, &self.raw_hunks, context)
    }
}

pub(crate) fn write_trace(
    path: &Path,
    record: &RewriteRecord,
    command: CommandName,
) -> Result<(), RunFailure> {
    let mut bytes = crate::render::to_safe_pretty_json(&SuccessEnvelope::new(command, record))
        .map_err(|_| RunFailure::operational(command))?;
    bytes.push(b'\n');
    write_new_file(path, &bytes, command)
}

/// Rejects a trace target that is already represented in the filesystem.
///
/// `write_trace` still creates the file exclusively because another process
/// can claim the path after this preflight check.
pub(crate) fn require_new_trace_path(path: &Path, command: CommandName) -> Result<(), RunFailure> {
    if super::is_standard_stream(path) {
        return Err(RunFailure::usage_with(
            command,
            "a trace path must be a new file",
        ));
    }
    super::replace::require_new_file_path(path, command)
}

pub(crate) fn write_diff(
    diff: &SafeDiff,
    context: DiffContext,
    color: bool,
    target: ReportTarget,
    command: CommandName,
) -> Result<(), RunFailure> {
    let bytes = match context {
        DiffContext::Full => diff.render_text(),
        DiffContext::Fixed | DiffContext::Sentence => diff.render_text_with_context(context),
        DiffContext::Inline => diff.render_text_with_context_and_color(context, color),
    }
    .into_bytes();
    match target {
        ReportTarget::Data => write_stdout(&bytes, command),
        ReportTarget::Diagnostic => write_stderr(&bytes, command),
    }
}

fn write_new_file(path: &Path, bytes: &[u8], command: CommandName) -> Result<(), RunFailure> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| {
            if error.kind() == io::ErrorKind::AlreadyExists {
                RunFailure::output_exists_at(command, path)
            } else {
                RunFailure::operational(command)
            }
        })?;
    file.write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(|_| RunFailure::operational(command))
}

fn write_stdout(bytes: &[u8], command: CommandName) -> Result<(), RunFailure> {
    let mut stream = io::stdout().lock();
    stream
        .write_all(bytes)
        .and_then(|()| stream.flush())
        .map_err(|_| RunFailure::operational(command))
}

fn write_stderr(bytes: &[u8], command: CommandName) -> Result<(), RunFailure> {
    let mut stream = io::stderr().lock();
    stream
        .write_all(bytes)
        .and_then(|()| stream.flush())
        .map_err(|_| RunFailure::operational(command))
}

fn greedy_line_hunks(source: &[&str], output: &[&str]) -> (Vec<DiffHunk>, Vec<excerpt::RawHunk>) {
    let mut hunks = Vec::new();
    let mut raw_hunks = Vec::new();
    let mut source_index = 0;
    let mut output_index = 0;
    while source_index < source.len() || output_index < output.len() {
        if source_index < source.len()
            && output_index < output.len()
            && source[source_index] == output[output_index]
        {
            source_index += 1;
            output_index += 1;
            continue;
        }
        let (diff_hunk, raw_hunk) = match next_sync(source, output, source_index, output_index) {
            Sync::Replace => {
                let pair = hunk(
                    "replace",
                    source_index,
                    output_index,
                    Some(source[source_index]),
                    Some(output[output_index]),
                );
                source_index += 1;
                output_index += 1;
                pair
            }
            Sync::Delete => {
                let pair = hunk(
                    "delete",
                    source_index,
                    output_index,
                    Some(source[source_index]),
                    None,
                );
                source_index += 1;
                pair
            }
            Sync::Insert => {
                let pair = hunk(
                    "insert",
                    source_index,
                    output_index,
                    None,
                    Some(output[output_index]),
                );
                output_index += 1;
                pair
            }
        };
        hunks.push(diff_hunk);
        raw_hunks.push(raw_hunk);
    }
    (hunks, raw_hunks)
}

enum Sync {
    Replace,
    Delete,
    Insert,
}

fn next_sync(source: &[&str], output: &[&str], source_index: usize, output_index: usize) -> Sync {
    if source_index >= source.len() {
        return Sync::Insert;
    }
    if output_index >= output.len() {
        return Sync::Delete;
    }
    let source_resync = find_line(output, output_index, source[source_index]);
    let output_resync = find_line(source, source_index, output[output_index]);
    match (source_resync, output_resync) {
        (None, None) => Sync::Replace,
        (Some(source_hit), Some(output_hit)) if source_hit <= output_hit => Sync::Insert,
        (Some(_) | None, Some(_)) => Sync::Delete,
        (Some(_), None) => Sync::Insert,
    }
}

fn find_line(lines: &[&str], start: usize, needle: &str) -> Option<usize> {
    lines
        .iter()
        .skip(start)
        .take(RESYNC_WINDOW)
        .position(|line| *line == needle)
}

fn hunk(
    kind: &'static str,
    source_index: usize,
    output_index: usize,
    source: Option<&str>,
    output: Option<&str>,
) -> (DiffHunk, excerpt::RawHunk) {
    let source_line = (source_index + 1).to_string();
    let output_line = (output_index + 1).to_string();
    let diff_hunk = DiffHunk {
        kind,
        source_line: source_line.clone(),
        output_line: output_line.clone(),
        source: source.map_or_else(String::new, escape_for_display),
        output: output.map_or_else(String::new, escape_for_display),
    };
    let raw_hunk = excerpt::RawHunk {
        kind,
        source_line,
        output_line,
        source: source.map(str::to_owned),
        output: output.map(str::to_owned),
    };
    (diff_hunk, raw_hunk)
}

fn split_display_lines(bytes: &[u8]) -> Vec<&str> {
    let text = std::str::from_utf8(bytes).unwrap_or("");
    if text.is_empty() {
        return Vec::new();
    }
    let mut lines = Vec::new();
    let bytes = text.as_bytes();
    let mut start = 0_usize;
    let mut index = 0_usize;
    while index < bytes.len() {
        match bytes[index] {
            b'\n' => {
                lines.push(&text[start..index]);
                index += 1;
                start = index;
            }
            b'\r' => {
                if bytes.get(index + 1) == Some(&b'\n') {
                    lines.push(&text[start..=index]);
                    index += 2;
                } else {
                    lines.push(&text[start..index]);
                    index += 1;
                }
                start = index;
            }
            _ => {
                index += 1;
            }
        }
    }
    lines.push(&text[start..]);
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn equal_documents_are_unchanged() {
        let diff = SafeDiff::compare(b"Hello world\n", b"Hello world\n");
        assert!(!diff.changed);
        assert_eq!(diff.hunks, []);
        assert!(
            diff.render_text()
                .contains("no diff: the original was kept")
        );
    }

    #[test]
    fn punctuation_change_is_one_escaped_replace() {
        let diff = SafeDiff::compare(b"Hello world\n", b"Hello, world!\n");
        assert!(diff.changed);
        assert_eq!(diff.hunks.len(), 1);
        assert_eq!(diff.hunks[0].kind, "replace");
        assert_eq!(diff.hunks[0].source, "Hello world");
        assert_eq!(diff.hunks[0].output, "Hello, world!");
    }

    #[test]
    fn control_characters_cannot_reach_the_rendered_diff() {
        let diff = SafeDiff::compare(b"safe\n", b"\x1b[31mdanger\r\n");
        assert_eq!(diff.hunks[0].output, "\\e[31mdanger\\r");
        assert!(!diff.render_text().contains('\u{1b}'));
        assert!(!diff.render_text().contains('\r'));
    }

    #[test]
    fn trace_preflight_rejects_existing_files_and_dangling_symlinks() {
        let directory = tempdir().expect("temporary directory");
        let existing = directory.path().join("trace.json");
        std::fs::write(&existing, b"keep").expect("write trace");
        let failure = require_new_trace_path(&existing, CommandName::Check)
            .expect_err("existing trace must be refused");
        assert_eq!(
            failure.body,
            crate::contract::ErrorBody::new(
                crate::contract::ErrorCategory::Policy,
                crate::contract::ErrorCode::OutputExists,
                false,
            )
            .with_diagnostic(&existing.to_string_lossy())
        );

        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;

            let dangling = directory.path().join("dangling.json");
            symlink(directory.path().join("missing.json"), &dangling)
                .expect("create dangling symlink");
            let failure = require_new_trace_path(&dangling, CommandName::Check)
                .expect_err("dangling symlink must reserve its path");
            assert_eq!(
                failure.body,
                crate::contract::ErrorBody::new(
                    crate::contract::ErrorCategory::Policy,
                    crate::contract::ErrorCode::OutputExists,
                    false,
                )
                .with_diagnostic(&dangling.to_string_lossy())
            );
        }
    }

    #[test]
    fn trace_preflight_rejects_a_missing_parent() {
        let directory = tempdir().expect("temporary directory");
        let trace = directory.path().join("missing").join("trace.json");
        let failure = require_new_trace_path(&trace, CommandName::Rewrite)
            .expect_err("missing trace parent must fail during preflight");
        assert_eq!(
            failure.body,
            crate::contract::ErrorBody::new(
                crate::contract::ErrorCategory::Operational,
                crate::contract::ErrorCode::OperationalFailure,
                true,
            )
        );
    }

    #[test]
    fn trace_preflight_rejects_standard_stream_dash() {
        let failure = require_new_trace_path(Path::new("-"), CommandName::Check)
            .expect_err("standard stream dash must not become a literal file");
        assert_eq!(
            failure.body,
            crate::contract::ErrorBody::new(
                crate::contract::ErrorCategory::Usage,
                crate::contract::ErrorCode::InvalidInvocation,
                false,
            )
        );
    }
}
