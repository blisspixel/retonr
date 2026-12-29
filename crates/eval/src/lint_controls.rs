//! Offline SHA-256 hash-only lint control verification and firing-rate reporting.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use rewrite_app::document_input::{read_direct_bounded, read_directory_bounded};

use rewrite_engine::lint::lint_text_bounded;
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use thiserror::Error;

use crate::writing_sample_library::WritingSampleLibrary;

#[path = "lint_controls_compare.rs"]
mod compare;
#[path = "lint_controls_math.rs"]
mod math;
#[path = "lint_controls_stats.rs"]
mod stats;

pub use compare::{
    LintControlCeilingDecision, LintControlCeilingReport, LintControlComparisonReport,
    LintControlFamilyDelta, LintControlsEvaluationEnvelope, MAX_LINT_CONTROLS_REPORT_BYTES,
    compare_lint_control_reports, evaluate_lint_control_ceiling, parse_lint_controls_report,
    parse_rate_per_10k_hundredths,
};
pub use stats::{
    DocumentRateSummary, FamilyRateSummary, LintControlsReport, RegisterRateSummary,
    StratumRateSummary,
};
use stats::{MeasuredDocument, aggregate_measurements};

/// Schema version for offline lint-control manifests and rate reports.
pub const LINT_CONTROLS_SCHEMA_VERSION: u32 = 1;
/// Maximum serialized byte size of one lint-control manifest file.
pub const MAX_LINT_CONTROL_MANIFEST_BYTES: usize = 1024 * 1024;
/// Maximum byte size of one offline control source document.
pub const MAX_LINT_CONTROL_DOCUMENT_BYTES: usize = 2 * 1024 * 1024;
/// Maximum entries in one lint-control manifest.
pub const MAX_LINT_CONTROL_ENTRIES: usize = 1024;
/// Minimum total word volume required before reporting `"sufficient"`.
pub const MIN_SUFFICIENT_WORDS: usize = 100_000;
/// Minimum verified document count required before reporting `"sufficient"`.
pub const MIN_SUFFICIENT_DOCUMENTS: usize = 30;
const MAX_LINT_EVAL_FINDINGS: usize = 65_536;

/// Versioned offline manifest referencing local control files only by SHA-256.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LintControlManifest {
    /// Contract schema version; must equal [`LINT_CONTROLS_SCHEMA_VERSION`].
    pub schema_version: u32,
    /// Stable manifest identifier.
    pub manifest_id: String,
    /// Must be `"none"` to enforce zero-redistribution controls.
    pub redistribution: String,
    /// Local document entries to verify and measure.
    pub entries: Vec<LintControlEntry>,
}

/// One SHA-256-verified control document entry inside a local directory.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LintControlEntry {
    /// Stable identifier for this control excerpt.
    pub sample_id: String,
    /// Safe POSIX-style relative path under `--controls-dir`.
    pub relative_path: String,
    /// Prose register category (for example, `technical_prose` or `essay`).
    pub register: String,
    /// BCP 47 language tag (for example, `en`).
    pub language: String,
    /// Declared license note for local provenance auditing.
    pub license: String,
    /// Lowercase SHA-256 hex digest of the raw UTF-8 file bytes.
    pub raw_file_sha256: String,
    /// Optional byte offset starting the measured slice (defaults to `0`).
    #[serde(default)]
    pub slice_start_byte: Option<usize>,
    /// Optional byte offset ending the measured slice (defaults to file end).
    #[serde(default)]
    pub slice_end_byte: Option<usize>,
    /// Lowercase SHA-256 hex digest of the measured UTF-8 byte slice.
    pub measured_slice_sha256: String,
    /// Exact word count of the measured byte slice.
    pub word_count: usize,
    /// Optional independence cluster identifier (defaults to `sample_id`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cluster_id: Option<String>,
    /// Optional era or decade label (for example, `"1990s"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub period: Option<String>,
    /// Optional source work title for local provenance auditing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_title: Option<String>,
    /// Optional canonical source URL recorded during local acquisition.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub canonical_url: Option<String>,
    /// Optional local retrieval date (for example, `"2026-04-01"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retrieval_date: Option<String>,
    /// Optional permitted evaluation purpose recorded under data policy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permitted_purpose: Option<String>,
    /// Optional required attribution notice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attribution: Option<String>,
    /// Optional reviewer disposition recorded for data-policy sign-off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reviewer_decision: Option<String>,
    /// Optional deterministic slice-selection rule label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slice_rule: Option<String>,
}

/// Failure while validating or measuring offline lint-control inputs.
#[derive(Debug, Error)]
pub enum LintControlError {
    /// Filesystem I/O failure.
    #[error("control I/O error: {0}")]
    Io(#[from] std::io::Error),
    /// Manifest JSON decoding failure.
    #[error("invalid control manifest JSON: {0}")]
    Json(#[from] serde_json::Error),
    /// Manifest exceeds the bounded size ceiling.
    #[error("control manifest exceeds {limit} bytes")]
    ManifestTooLarge {
        /// Maximum permitted manifest byte count.
        limit: usize,
    },
    /// Unsupported manifest schema version.
    #[error("unsupported lint control schema version: {0}")]
    UnsupportedSchemaVersion(u32),
    /// Required manifest or entry field is empty, invalid, or out of range.
    #[error("invalid lint control field `{0}`")]
    InvalidField(&'static str),
    /// Manifest attempted to declare redistribution other than `"none"`.
    #[error("lint control manifest redistribution must be \"none\", got {0:?}")]
    RedistributionMustBeNone(String),
    /// Duplicate `sample_id` in manifest entries.
    #[error("duplicate sample_id `{0}` in lint control manifest")]
    DuplicateSampleId(String),
    /// Relative path traverses outside the control root or uses unsafe segments.
    #[error("unsafe control path `{0}`")]
    UnsafePath(String),
    /// Control root, manifest, or component is a symlink.
    #[error("symlink refused in control path `{0}`")]
    SymlinkRefused(String),
    /// Control file exceeds the per-document byte bound.
    #[error("control sample `{sample_id}` exceeds {limit} bytes")]
    FileTooLarge {
        /// Offending sample identifier.
        sample_id: String,
        /// Per-document byte limit.
        limit: usize,
    },
    /// Control file is not valid UTF-8.
    #[error("control sample `{sample_id}` is not valid UTF-8")]
    InvalidUtf8 {
        /// Offending sample identifier.
        sample_id: String,
    },
    /// SHA-256 verification failed on raw file or measured slice.
    #[error("SHA-256 mismatch on `{sample_id}` ({role})")]
    DigestMismatch {
        /// Offending sample identifier.
        sample_id: String,
        /// Either `"raw_file"` or `"measured_slice"`.
        role: &'static str,
    },
    /// Declared slice boundaries are inverted, out of range, or split a code point.
    #[error("invalid UTF-8 slice boundaries for `{sample_id}`")]
    InvalidSliceBounds {
        /// Offending sample identifier.
        sample_id: String,
    },
    /// Exact verified word count disagreed with the measured slice.
    #[error("word count mismatch for `{sample_id}`: expected {expected}, measured {actual}")]
    WordCountMismatch {
        /// Offending sample identifier.
        sample_id: String,
        /// Expected count recorded in the manifest.
        expected: usize,
        /// Measured word count on the verified slice.
        actual: usize,
    },
    /// Document exceeded bounded finding collection ceiling.
    #[error("finding ceiling exceeded for `{sample_id}`")]
    FindingLimitExceeded {
        /// Offending sample identifier.
        sample_id: String,
    },
}

/// Parses and validates a local [`LintControlManifest`] from JSON text.
///
/// # Errors
///
/// Returns [`LintControlError`] when JSON is malformed, exceeds limits, uses an
/// unsupported version, permits redistribution, or has invalid entries.
pub fn parse_lint_control_manifest(input: &str) -> Result<LintControlManifest, LintControlError> {
    if input.len() > MAX_LINT_CONTROL_MANIFEST_BYTES {
        return Err(LintControlError::ManifestTooLarge {
            limit: MAX_LINT_CONTROL_MANIFEST_BYTES,
        });
    }
    let manifest: LintControlManifest = serde_json::from_str(input)?;
    validate_manifest(&manifest)?;
    Ok(manifest)
}

/// Verifies local files against SHA-256 digests and computes firing rates without network I/O.
///
/// # Errors
///
/// Refuses symlinked roots or files, unsafe relative paths, oversized inputs,
/// invalid UTF-8, digest mismatches, invalid slice bounds, and word-count
/// discrepancies before reporting.
pub fn verify_and_measure_lint_controls(
    manifest_path: &Path,
    controls_dir: &Path,
) -> Result<LintControlsReport, LintControlError> {
    verify_non_symlink_dir(controls_dir)?;
    let manifest_bytes =
        read_direct_non_symlink(manifest_path, MAX_LINT_CONTROL_MANIFEST_BYTES, || {
            LintControlError::ManifestTooLarge {
                limit: MAX_LINT_CONTROL_MANIFEST_BYTES,
            }
        })?;
    let manifest_text = String::from_utf8(manifest_bytes)
        .map_err(|_| LintControlError::InvalidField("manifest_utf8"))?;
    let manifest = parse_lint_control_manifest(&manifest_text)?;

    let mut measured = Vec::with_capacity(manifest.entries.len());
    for entry in &manifest.entries {
        let _resolved = resolve_contained_file(controls_dir, &entry.relative_path)?;
        let raw_bytes = match read_directory_bounded(
            controls_dir,
            Path::new(&entry.relative_path),
            MAX_LINT_CONTROL_DOCUMENT_BYTES,
        ) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::InvalidData => {
                return Err(LintControlError::FileTooLarge {
                    sample_id: entry.sample_id.clone(),
                    limit: MAX_LINT_CONTROL_DOCUMENT_BYTES,
                });
            }
            Err(error) if error.kind() == io::ErrorKind::InvalidInput => {
                return Err(classify_invalid_input(
                    &controls_dir.join(&entry.relative_path),
                    &entry.relative_path,
                ));
            }
            Err(error) => return Err(LintControlError::Io(error)),
        };
        if sha256_hex(&raw_bytes) != entry.raw_file_sha256.to_ascii_lowercase() {
            return Err(LintControlError::DigestMismatch {
                sample_id: entry.sample_id.clone(),
                role: "raw_file",
            });
        }
        let text = String::from_utf8(raw_bytes).map_err(|_| LintControlError::InvalidUtf8 {
            sample_id: entry.sample_id.clone(),
        })?;
        let slice = verified_slice(&text, entry)?;
        let cluster_id = entry.cluster_id.as_deref().unwrap_or(&entry.sample_id);
        let period = entry.period.as_deref().unwrap_or("unspecified");
        measured.push(measure_slice(
            &entry.sample_id,
            cluster_id,
            &entry.register,
            period,
            &entry.language,
            slice,
        )?);
    }

    Ok(aggregate_measurements(
        "local_control_manifest",
        manifest.manifest_id,
        &measured,
    ))
}

/// Measures firing rates across checked-in writing samples without emitting prose text.
///
/// # Errors
///
/// Returns [`LintControlError::FindingLimitExceeded`] when a sample exceeds the
/// bounded finding ceiling.
pub fn measure_writing_sample_library_lint_rates(
    library: &WritingSampleLibrary,
) -> Result<LintControlsReport, LintControlError> {
    let mut measured = Vec::with_capacity(library.samples.len());
    for sample in &library.samples {
        let cluster_id = sample.source_title.as_deref().unwrap_or(&sample.id);
        let period = sample.year.map_or_else(
            || "unspecified".to_owned(),
            |year| format!("{}s", (year / 10) * 10),
        );
        measured.push(measure_slice(
            &sample.id,
            cluster_id,
            &sample.channel,
            &period,
            &sample.language,
            &sample.excerpt,
        )?);
    }
    Ok(aggregate_measurements(
        "writing_sample_library",
        library.library_id.clone(),
        &measured,
    ))
}

fn validate_manifest(manifest: &LintControlManifest) -> Result<(), LintControlError> {
    if manifest.schema_version != LINT_CONTROLS_SCHEMA_VERSION {
        return Err(LintControlError::UnsupportedSchemaVersion(
            manifest.schema_version,
        ));
    }
    if !valid_metadata_field(&manifest.manifest_id) {
        return Err(LintControlError::InvalidField("manifest_id"));
    }
    if manifest.redistribution != "none" {
        return Err(LintControlError::RedistributionMustBeNone(
            manifest.redistribution.clone(),
        ));
    }
    if manifest.entries.is_empty() || manifest.entries.len() > MAX_LINT_CONTROL_ENTRIES {
        return Err(LintControlError::InvalidField("entries"));
    }
    let mut seen = BTreeSet::new();
    let mut slices = BTreeSet::new();
    for entry in &manifest.entries {
        if !valid_metadata_field(&entry.sample_id) {
            return Err(LintControlError::InvalidField("sample_id"));
        }
        if !seen.insert(entry.sample_id.as_str()) {
            return Err(LintControlError::DuplicateSampleId(entry.sample_id.clone()));
        }
        if !valid_metadata_field(&entry.register)
            || !valid_metadata_field(&entry.language)
            || !valid_metadata_field(&entry.license)
            || entry.word_count == 0
            || !is_sha256_hex(&entry.raw_file_sha256)
            || !is_sha256_hex(&entry.measured_slice_sha256)
        {
            return Err(LintControlError::InvalidField("entry_metadata"));
        }
        // Two paths or source files can still supply the same measured prose.
        if !slices.insert(entry.measured_slice_sha256.to_ascii_lowercase()) {
            return Err(LintControlError::InvalidField("duplicate_measured_slice"));
        }
        validate_optional_entry_fields(entry)?;
    }
    Ok(())
}

fn validate_optional_entry_fields(entry: &LintControlEntry) -> Result<(), LintControlError> {
    for (field, value, limit) in [
        ("cluster_id", entry.cluster_id.as_deref(), 256),
        ("period", entry.period.as_deref(), 256),
        ("source_title", entry.source_title.as_deref(), 1_024),
        ("canonical_url", entry.canonical_url.as_deref(), 1_024),
        ("retrieval_date", entry.retrieval_date.as_deref(), 256),
        ("permitted_purpose", entry.permitted_purpose.as_deref(), 256),
        ("attribution", entry.attribution.as_deref(), 1_024),
        ("reviewer_decision", entry.reviewer_decision.as_deref(), 256),
        ("slice_rule", entry.slice_rule.as_deref(), 256),
    ] {
        if let Some(text) = value
            && !valid_bounded_metadata(text, limit)
        {
            return Err(LintControlError::InvalidField(field));
        }
    }
    Ok(())
}

fn verified_slice<'a>(
    text: &'a str,
    entry: &LintControlEntry,
) -> Result<&'a str, LintControlError> {
    let start = entry.slice_start_byte.unwrap_or(0);
    let end = entry.slice_end_byte.unwrap_or(text.len());
    if start > end
        || end > text.len()
        || !text.is_char_boundary(start)
        || !text.is_char_boundary(end)
    {
        return Err(LintControlError::InvalidSliceBounds {
            sample_id: entry.sample_id.clone(),
        });
    }
    let slice = &text[start..end];
    if sha256_hex(slice.as_bytes()) != entry.measured_slice_sha256.to_ascii_lowercase() {
        return Err(LintControlError::DigestMismatch {
            sample_id: entry.sample_id.clone(),
            role: "measured_slice",
        });
    }
    let words = count_words(slice);
    if words != entry.word_count {
        return Err(LintControlError::WordCountMismatch {
            sample_id: entry.sample_id.clone(),
            expected: entry.word_count,
            actual: words,
        });
    }
    Ok(slice)
}

fn measure_slice(
    sample_id: &str,
    cluster_id: &str,
    register: &str,
    period: &str,
    language: &str,
    slice: &str,
) -> Result<MeasuredDocument, LintControlError> {
    let findings = lint_text_bounded(slice, MAX_LINT_EVAL_FINDINGS).map_err(|_| {
        LintControlError::FindingLimitExceeded {
            sample_id: sample_id.to_owned(),
        }
    })?;
    let mut findings_by_rule = BTreeMap::new();
    for finding in &findings {
        *findings_by_rule
            .entry(finding.rule_id.clone())
            .or_insert(0_usize) += 1;
    }
    Ok(MeasuredDocument {
        sample_id: sample_id.to_owned(),
        cluster_id: cluster_id.to_owned(),
        register: register.to_owned(),
        period: period.to_owned(),
        language: language.to_owned(),
        words: count_words(slice),
        findings_by_rule,
        total_findings: findings.len(),
    })
}

fn verify_non_symlink_dir(path: &Path) -> Result<(), LintControlError> {
    let meta = fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() {
        return Err(LintControlError::SymlinkRefused(path.display().to_string()));
    }
    if !meta.is_dir() {
        return Err(LintControlError::UnsafePath(path.display().to_string()));
    }
    Ok(())
}

fn resolve_contained_file(root: &Path, relative_path: &str) -> Result<PathBuf, LintControlError> {
    if relative_path.is_empty()
        || relative_path.starts_with('/')
        || relative_path.contains('\\')
        || relative_path.contains(':')
        || relative_path.contains('\0')
    {
        return Err(LintControlError::UnsafePath(relative_path.to_owned()));
    }
    let rel = Path::new(relative_path);
    let mut parts = Vec::new();
    for component in rel.components() {
        match component {
            Component::Normal(part) => parts.push(part),
            _ => return Err(LintControlError::UnsafePath(relative_path.to_owned())),
        }
    }
    if parts.is_empty() {
        return Err(LintControlError::UnsafePath(relative_path.to_owned()));
    }

    let mut current = root.to_path_buf();
    for (idx, part) in parts.iter().enumerate() {
        current.push(part);
        let meta = fs::symlink_metadata(&current)?;
        if meta.file_type().is_symlink() {
            return Err(LintControlError::SymlinkRefused(relative_path.to_owned()));
        }
        let is_last = idx + 1 == parts.len();
        if (is_last && !meta.is_file()) || (!is_last && !meta.is_dir()) {
            return Err(LintControlError::UnsafePath(relative_path.to_owned()));
        }
    }
    Ok(current)
}

fn valid_metadata_field(value: &str) -> bool {
    valid_bounded_metadata(value, 256)
}

fn valid_bounded_metadata(value: &str, max_bytes: usize) -> bool {
    let trimmed = value.trim();
    !trimmed.is_empty()
        && trimmed.len() <= max_bytes
        && !trimmed.chars().any(|ch| {
            ch.is_control()
                || matches!(
                    ch,
                    '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{200E}' | '\u{200F}' | '\u{061C}'
                )
        })
}

fn read_direct_non_symlink(
    path: &Path,
    limit: usize,
    too_large: impl FnOnce() -> LintControlError,
) -> Result<Vec<u8>, LintControlError> {
    let display = path.display().to_string();
    let meta = fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() {
        return Err(LintControlError::SymlinkRefused(display));
    }
    match read_direct_bounded(path, limit) {
        Ok(bytes) => Ok(bytes),
        Err(error) if error.kind() == io::ErrorKind::InvalidData => Err(too_large()),
        Err(error) if error.kind() == io::ErrorKind::InvalidInput => {
            Err(classify_invalid_input(path, &display))
        }
        Err(error) => Err(LintControlError::Io(error)),
    }
}

fn classify_invalid_input(path: &Path, label: &str) -> LintControlError {
    if fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_symlink()) {
        LintControlError::SymlinkRefused(label.to_owned())
    } else {
        LintControlError::UnsafePath(label.to_owned())
    }
}

fn count_words(text: &str) -> usize {
    text.split_whitespace()
        .filter(|token| token.chars().any(char::is_alphanumeric))
        .count()
}

fn is_sha256_hex(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(out, "{byte:02x}");
    }
    out
}

#[cfg(test)]
#[path = "lint_controls_tests.rs"]
mod tests;
