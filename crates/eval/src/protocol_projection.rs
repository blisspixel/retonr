//! Deterministic zero-network projection of preregistered evaluation suites
//! into immutable schema-9 generation qualification records.
//!
//! Projected plans are inert data artifacts. They grant no qualification,
//! activation, launch, runtime, or live-use authority.

use std::collections::{BTreeMap, BTreeSet};

use rewrite_model::{
    ArtifactId, ExpectedOutput, GenerationCaseId, GenerationCaseManifestV1,
    GenerationCaseManifestV1Input, GenerationClusterRecordV1,
    GenerationDeterministicCaseContractV1, GenerationDeterministicCaseContractV1Input,
    GenerationRepetitionRecordV1, GenerationSuiteManifestV1, MAX_GENERATION_SUITE_CASES,
    ReferenceJudgment,
};
use rewrite_types::{Digest, RewriteStatus};
use thiserror::Error;

use crate::{EditorialCase, EditorialCaseKind, EditorialCorpus, parse_editorial_corpus};

mod report;
mod smoke;
#[cfg(test)]
mod tests;

pub use report::{
    EditorialProjectionReport, EditorialProjectionSummary,
    PROTOCOL_PROJECTION_REPORT_SCHEMA_VERSION, ProjectedRepetitionSummary,
    StageOneSmokeProjectionReport, build_editorial_projection_report,
    build_stage_one_smoke_projection_report,
};
pub use smoke::project_stage_one_smoke_suite;

const STAGE_ONE_PROTOCOL_DOMAIN: &[u8] = b"retonr:protocol-plan:stage-1-smoke:v1\0";
const STAGE_TWO_PROTOCOL_DOMAIN: &[u8] = b"retonr:protocol-plan:stage-2-editorial:v1\0";
const FULL_EDITORIAL_PROTOCOL_DOMAIN: &[u8] = b"retonr:protocol-plan:full-editorial:v1\0";
const CLUSTER_POLICY_DOMAIN: &[u8] = b"retonr:protocol-cluster-policy:v1\0";
const LANGUAGE_DIGEST_DOMAIN: &[u8] = b"retonr:protocol-language:v1\0";
const MODE_DIGEST_DOMAIN: &[u8] = b"retonr:protocol-mode:v1\0";
const FORMAT_DIGEST_DOMAIN: &[u8] = b"retonr:protocol-format:v1\0";
const REPETITION_POLICY_DOMAIN: &[u8] = b"retonr:protocol-repetition-policy:v1\0";
const SHUFFLE_ORDER_DOMAIN: &[u8] = b"retonr:protocol-repetition-shuffle:v1\0";

const PLAIN_TEXT_FORMAT: &str = "text/plain;charset=utf-8";
const EDITORIAL_MODE: &str = "plain-text-editorial";

const EDITORIAL_QUALITY_CORPUS_JSON: &str = include_str!("../fixtures/editorial_quality_v1.json");
const EDITORIAL_SLOP_CORPUS_JSON: &str = include_str!("../fixtures/editorial_slop_v1.json");
const EDITORIAL_PROSE_CORPUS_JSON: &str = include_str!("../fixtures/editorial_prose_v1.json");
const EDITORIAL_MODEL_IMPRESSIONS_JSON: &str =
    include_str!("../fixtures/editorial_model_impressions_v1.json");
const EDITORIAL_ASSISTANT_RESIDUE_JSON: &str =
    include_str!("../fixtures/editorial_assistant_residue_v1.json");

/// Failure while deterministically projecting an evaluation protocol suite.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum ProtocolProjectionError {
    /// No cases were supplied to project.
    #[error("protocol projection requires at least one case")]
    EmptySuite,
    /// Total cases exceed `MAX_GENERATION_SUITE_CASES`.
    #[error("protocol projection exceeds the maximum suite case limit")]
    TooManyCases,
    /// Two projected cases resolved to the same canonical case key.
    #[error("protocol projection encountered a duplicate case key")]
    DuplicateCaseKey,
    /// A checked-in editorial corpus failed schema validation.
    #[error("checked-in editorial corpus failed validation")]
    InvalidEditorialCorpus,
    /// A case had no valid non-empty protected term or anchor token.
    #[error("protocol projection could not derive a protected anchor term")]
    MissingProtectedTerm,
    /// Underlying immutable generation qualification contract rejected the input.
    #[error("protocol projection failed immutable contract validation")]
    ContractRejected,
}

/// Deterministic presentation order for one suite repetition.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RepetitionOrderKind {
    /// Semantic protocol order.
    Fixed,
    /// Exact reverse of semantic protocol order.
    Reversed,
    /// Deterministic SHA-256 keyed permutation of semantic protocol order.
    Shuffled,
}

impl RepetitionOrderKind {
    /// Returns the stable machine label for this repetition ordering strategy.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Fixed => "fixed",
            Self::Reversed => "reversed",
            Self::Shuffled => "shuffled",
        }
    }
}

/// Exact projected source material paired with one immutable case identity.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectedCaseMaterial {
    /// Content-derived generation case identity.
    pub case_id: GenerationCaseId,
    /// Canonical machine key shared with the case manifest and contract.
    pub case_key: String,
    /// Exact UTF-8 source bytes bound by SHA-256 digest in the case manifest.
    pub source_bytes: Vec<u8>,
}

/// Complete inert projection of one qualification suite into schema-9 records.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectedGenerationSuitePlan {
    /// Unique cluster declarations in ascending cluster-key order.
    pub clusters: Vec<GenerationClusterRecordV1>,
    /// Case manifests in exact semantic protocol order.
    pub cases: Vec<GenerationCaseManifestV1>,
    /// Deterministic case contracts aligned one-for-one with `cases`.
    pub contracts: Vec<GenerationDeterministicCaseContractV1>,
    /// Ordered suite manifest committing to `cases` and the protocol digest.
    pub suite: GenerationSuiteManifestV1,
    /// Exact UTF-8 source bytes aligned one-for-one with `cases`.
    pub source_materials: Vec<ProjectedCaseMaterial>,
}

/// One projected repetition record paired with its exact ordered case sequence.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectedRepetitionOrder {
    /// Ordering strategy applied for this repetition.
    pub order_kind: RepetitionOrderKind,
    /// Immutable schema-9 repetition record bound to the suite manifest.
    pub repetition: GenerationRepetitionRecordV1,
    /// Exact ordered sequence of case identities for this repetition.
    pub ordered_case_ids: Vec<GenerationCaseId>,
}

/// Complete Stage 1 smoke projection: 8 cases and 3 ordered repetitions.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StageOneSmokePlan {
    /// Projected 8-case Stage 1 smoke suite plan.
    pub suite_plan: ProjectedGenerationSuitePlan,
    /// Three preregistered repetitions: fixed, reversed, and deterministic shuffle.
    pub repetitions: Vec<ProjectedRepetitionOrder>,
}

/// Deterministically projects the checked-in Stage 2 synthetic editorial corpora
/// (`editorial_quality_v1.json` and `editorial_slop_v1.json`) into one ordered
/// schema-9 suite plan.
///
/// # Errors
///
/// Returns [`ProtocolProjectionError`] if corpus parsing or contract validation fails.
pub fn project_stage_two_editorial_suite()
-> Result<ProjectedGenerationSuitePlan, ProtocolProjectionError> {
    let quality = parse_editorial_corpus(EDITORIAL_QUALITY_CORPUS_JSON)
        .map_err(|_| ProtocolProjectionError::InvalidEditorialCorpus)?;
    let slop = parse_editorial_corpus(EDITORIAL_SLOP_CORPUS_JSON)
        .map_err(|_| ProtocolProjectionError::InvalidEditorialCorpus)?;
    project_editorial_corpora_suite(Digest::sha256(STAGE_TWO_PROTOCOL_DOMAIN), &[quality, slop])
}

/// Deterministically projects all five checked-in synthetic editorial corpora
/// (quality, slop, prose, model impressions, and assistant residue) into one
/// ordered schema-9 suite plan.
///
/// # Errors
///
/// Returns [`ProtocolProjectionError`] if corpus parsing or contract validation fails.
pub fn project_full_checked_in_editorial_suite()
-> Result<ProjectedGenerationSuitePlan, ProtocolProjectionError> {
    let corpora = [
        EDITORIAL_QUALITY_CORPUS_JSON,
        EDITORIAL_SLOP_CORPUS_JSON,
        EDITORIAL_PROSE_CORPUS_JSON,
        EDITORIAL_MODEL_IMPRESSIONS_JSON,
        EDITORIAL_ASSISTANT_RESIDUE_JSON,
    ]
    .into_iter()
    .map(|raw| {
        parse_editorial_corpus(raw).map_err(|_| ProtocolProjectionError::InvalidEditorialCorpus)
    })
    .collect::<Result<Vec<_>, _>>()?;
    project_editorial_corpora_suite(Digest::sha256(FULL_EDITORIAL_PROTOCOL_DOMAIN), &corpora)
}

/// Deterministically projects one or more validated [`EditorialCorpus`] sets
/// into immutable schema-9 cluster, case, deterministic-contract, and suite records.
///
/// # Errors
///
/// Returns [`ProtocolProjectionError`] for empty suites, suites exceeding
/// `MAX_GENERATION_SUITE_CASES`, duplicate case keys across corpora, missing
/// anchor terms, or immutable contract rejection.
pub fn project_editorial_corpora_suite(
    protocol_digest: Digest,
    corpora: &[EditorialCorpus],
) -> Result<ProjectedGenerationSuitePlan, ProtocolProjectionError> {
    let total_cases: usize = corpora.iter().map(|corpus| corpus.cases.len()).sum();
    if total_cases == 0 {
        return Err(ProtocolProjectionError::EmptySuite);
    }
    if total_cases > MAX_GENERATION_SUITE_CASES {
        return Err(ProtocolProjectionError::TooManyCases);
    }

    let mode_digest = domain_digest(MODE_DIGEST_DOMAIN, EDITORIAL_MODE);
    let format_digest = domain_digest(FORMAT_DIGEST_DOMAIN, PLAIN_TEXT_FORMAT);

    let mut cluster_map: BTreeMap<String, GenerationClusterRecordV1> = BTreeMap::new();
    let mut seen_case_keys = BTreeSet::new();
    let mut cases = Vec::with_capacity(total_cases);
    let mut contracts = Vec::with_capacity(total_cases);
    let mut source_materials = Vec::with_capacity(total_cases);

    for corpus in corpora {
        for case in &corpus.cases {
            if !seen_case_keys.insert(case.id.as_str()) {
                return Err(ProtocolProjectionError::DuplicateCaseKey);
            }
            let cluster_key = format!("editorial_{}", case.channel);
            let cluster = get_or_insert_cluster(&mut cluster_map, &cluster_key)?;
            let projected =
                project_single_editorial_case(&cluster, case, &mode_digest, &format_digest)?;
            cases.push(projected.0);
            contracts.push(projected.1);
            source_materials.push(projected.2);
        }
    }

    let suite = GenerationSuiteManifestV1::new(protocol_digest, &cases)
        .map_err(|_| ProtocolProjectionError::ContractRejected)?;

    Ok(ProjectedGenerationSuitePlan {
        clusters: cluster_map.into_values().collect(),
        cases,
        contracts,
        suite,
        source_materials,
    })
}

/// Projects the three standard preregistered repetition orders (`Fixed`,
/// `Reversed`, `Shuffled`) for any immutable [`GenerationSuiteManifestV1`].
///
/// # Errors
///
/// Returns [`ProtocolProjectionError`] if repetition record derivation fails.
pub fn project_suite_repetitions(
    suite: &GenerationSuiteManifestV1,
) -> Result<Vec<ProjectedRepetitionOrder>, ProtocolProjectionError> {
    let base_ids = suite.case_ids();
    let orders = [
        (0_u32, RepetitionOrderKind::Fixed),
        (1_u32, RepetitionOrderKind::Reversed),
        (2_u32, RepetitionOrderKind::Shuffled),
    ];
    let mut result = Vec::with_capacity(orders.len());
    for (ordinal, order_kind) in orders {
        let policy_digest = domain_digest(REPETITION_POLICY_DOMAIN, order_kind.as_str());
        let repetition = GenerationRepetitionRecordV1::new(suite, ordinal, policy_digest)
            .map_err(|_| ProtocolProjectionError::ContractRejected)?;
        let ordered_case_ids = match order_kind {
            RepetitionOrderKind::Fixed => base_ids.to_vec(),
            RepetitionOrderKind::Reversed => base_ids.iter().rev().cloned().collect(),
            RepetitionOrderKind::Shuffled => deterministic_shuffle(suite, ordinal, base_ids),
        };
        result.push(ProjectedRepetitionOrder {
            order_kind,
            repetition,
            ordered_case_ids,
        });
    }
    Ok(result)
}

fn project_single_editorial_case(
    cluster: &GenerationClusterRecordV1,
    case: &EditorialCase,
    mode_digest: &Digest,
    format_digest: &Digest,
) -> Result<
    (
        GenerationCaseManifestV1,
        GenerationDeterministicCaseContractV1,
        ProjectedCaseMaterial,
    ),
    ProtocolProjectionError,
> {
    let source_bytes = case.source.as_bytes().to_vec();
    let source_digest = Digest::sha256(&source_bytes);
    let source_artifact_id = ArtifactId::from_digest(source_digest.clone());
    let source_byte_count =
        u64::try_from(source_bytes.len()).map_err(|_| ProtocolProjectionError::ContractRejected)?;
    let language_digest = domain_digest(LANGUAGE_DIGEST_DOMAIN, &case.language);

    let protected_terms = derive_editorial_protected_terms(case)?;
    let rubric_clause_ids = canonical_sorted_unique(case.target_rules.iter().cloned());

    let (evaluation_category, expected_status, expected_output) = match case.kind {
        EditorialCaseKind::Finding if case.reference_revision.is_some() => (
            "editorial_finding",
            RewriteStatus::Rewritten,
            ExpectedOutput::Candidate,
        ),
        EditorialCaseKind::Finding => (
            "editorial_finding_review_only",
            RewriteStatus::UnchangedIdentical,
            ExpectedOutput::Source,
        ),
        EditorialCaseKind::CleanControl => (
            "editorial_clean_control",
            RewriteStatus::UnchangedIdentical,
            ExpectedOutput::Source,
        ),
    };

    let contract =
        GenerationDeterministicCaseContractV1::new(GenerationDeterministicCaseContractV1Input {
            case_key: case.id.clone(),
            source_artifact_id: source_artifact_id.clone(),
            source_digest: source_digest.clone(),
            source_byte_count,
            language_digest: language_digest.clone(),
            mode_digest: mode_digest.clone(),
            format_digest: format_digest.clone(),
            evaluation_category: evaluation_category.to_owned(),
            protected_terms,
            reference_judgment: ReferenceJudgment::Acceptable,
            expected_status,
            expected_reason: None,
            expected_output,
            rubric_clause_ids,
        })
        .map_err(|_| ProtocolProjectionError::ContractRejected)?;

    let manifest = GenerationCaseManifestV1::new(
        cluster,
        GenerationCaseManifestV1Input {
            case_key: case.id.clone(),
            source_artifact_id,
            source_digest,
            source_byte_count,
            case_contract_digest: contract.contract_digest().clone(),
            language_digest,
            mode_digest: mode_digest.clone(),
            format_digest: format_digest.clone(),
        },
    )
    .map_err(|_| ProtocolProjectionError::ContractRejected)?;

    let material = ProjectedCaseMaterial {
        case_id: manifest.case_id().clone(),
        case_key: case.id.clone(),
        source_bytes,
    };
    Ok((manifest, contract, material))
}

fn derive_editorial_protected_terms(
    case: &EditorialCase,
) -> Result<Vec<String>, ProtocolProjectionError> {
    if !case.protected_terms.is_empty() {
        for term in &case.protected_terms {
            if term.is_empty() || !case.source.contains(term.as_str()) {
                return Err(ProtocolProjectionError::MissingProtectedTerm);
            }
            if let Some(reference) = &case.reference_revision
                && !reference.contains(term.as_str())
            {
                return Err(ProtocolProjectionError::MissingProtectedTerm);
            }
        }
        return Ok(canonical_sorted_unique(
            case.protected_terms.iter().cloned(),
        ));
    }
    let candidate_tokens = extract_words(&case.source);
    if let Some(reference) = &case.reference_revision {
        let reference_words: BTreeSet<String> = extract_words(reference).into_iter().collect();
        if let Some(shared) = candidate_tokens
            .iter()
            .filter(|token| reference_words.contains(token.as_str()))
            .max_by(|left, right| left.len().cmp(&right.len()).then_with(|| right.cmp(left)))
        {
            return Ok(vec![shared.clone()]);
        }
        let reference_tokens: BTreeSet<&str> = reference.split_whitespace().collect();
        return case
            .source
            .split_whitespace()
            .filter(|token| reference_tokens.contains(token))
            .max_by(|left, right| left.len().cmp(&right.len()).then_with(|| right.cmp(left)))
            .map(|shared| vec![shared.to_owned()])
            .ok_or(ProtocolProjectionError::MissingProtectedTerm);
    }
    if let Some(anchor) = candidate_tokens
        .iter()
        .max_by(|left, right| left.len().cmp(&right.len()).then_with(|| right.cmp(left)))
    {
        return Ok(vec![anchor.clone()]);
    }
    case.source
        .split_whitespace()
        .next()
        .map(|token| vec![token.to_owned()])
        .ok_or(ProtocolProjectionError::MissingProtectedTerm)
}

fn extract_words(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut current = String::new();
    for character in text.chars() {
        if character.is_alphanumeric() {
            current.push(character);
        } else if !current.is_empty() {
            words.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        words.push(current);
    }
    words
}

fn get_or_insert_cluster(
    map: &mut BTreeMap<String, GenerationClusterRecordV1>,
    cluster_key: &str,
) -> Result<GenerationClusterRecordV1, ProtocolProjectionError> {
    if let Some(existing) = map.get(cluster_key) {
        return Ok(existing.clone());
    }
    let policy_digest = domain_digest(CLUSTER_POLICY_DOMAIN, cluster_key);
    let record = GenerationClusterRecordV1::new(cluster_key, policy_digest)
        .map_err(|_| ProtocolProjectionError::ContractRejected)?;
    map.insert(cluster_key.to_owned(), record.clone());
    Ok(record)
}

fn deterministic_shuffle(
    suite: &GenerationSuiteManifestV1,
    repetition_ordinal: u32,
    case_ids: &[GenerationCaseId],
) -> Vec<GenerationCaseId> {
    let mut keyed: Vec<(Digest, &GenerationCaseId)> = case_ids
        .iter()
        .map(|case_id| {
            let mut seed = Vec::with_capacity(SHUFFLE_ORDER_DOMAIN.len() + 64 + 4 + 64);
            seed.extend_from_slice(SHUFFLE_ORDER_DOMAIN);
            seed.extend_from_slice(suite.suite_manifest_id().digest().as_str().as_bytes());
            seed.extend_from_slice(&repetition_ordinal.to_be_bytes());
            seed.extend_from_slice(case_id.digest().as_str().as_bytes());
            (Digest::sha256(&seed), case_id)
        })
        .collect();
    keyed.sort_unstable_by(|left, right| left.0.as_str().cmp(right.0.as_str()));
    keyed.into_iter().map(|(_, id)| id.clone()).collect()
}

fn canonical_sorted_unique(values: impl IntoIterator<Item = String>) -> Vec<String> {
    values
        .into_iter()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

fn domain_digest(domain: &[u8], value: &str) -> Digest {
    let mut bytes = Vec::with_capacity(domain.len() + value.len());
    bytes.extend_from_slice(domain);
    bytes.extend_from_slice(value.as_bytes());
    Digest::sha256(&bytes)
}
