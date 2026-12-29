//! Algorithm-agile provenance records and offline policy enforcement for
//! retained runtime-source evidence.
//!
//! This module versions verification records by authority profile and signature
//! suite so retained historical classical RSA evidence stays distinct from
//! prospective CNSA 2.0 / FIPS 204 post-quantum compliance without relabeling
//! historical RSA records as post-quantum, inventing cryptography, fabricating
//! upstream PQ keys, or falsifying historical timestamps.

use rewrite_types::Digest;
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256, Sha384, Sha512};
use thiserror::Error;

mod parse;
mod pq_verify;
mod verify;

#[cfg(test)]
mod tests;

pub use pq_verify::{
    KeySeparationEntry, ML_DSA_87_RHO_PREFIX_BYTES, ML_DSA_87_SIGNING_CONTEXT,
    prospective_ml_dsa_87_signing_payload, verify_provenance_bundle_key_separation,
    verify_rfc10073_key_separation,
};
pub use verify::{
    AlpinePublicKeyMaterial, ProvenanceVerificationInput, VerifiedRetainedSourceProvenance,
    verify_retained_source_provenance,
};
pub(super) use verify::{ProductionHistoricalInputs, build_production_historical_provenance};

/// Canonical schema version for algorithm-agile retained-source provenance records.
pub const RETAINED_SOURCE_PROVENANCE_SCHEMA_VERSION: u32 = 1;
/// Hard byte ceiling for one canonical encoded provenance record.
pub const MAXIMUM_PROVENANCE_RECORD_BYTES: usize = 64 * 1024;
/// Exact NIST FIPS 204 ML-DSA-87 public key byte length.
pub const ML_DSA_87_PUBLIC_KEY_BYTES: usize = 2_592;
/// Exact NIST FIPS 204 ML-DSA-87 signature byte length.
pub const ML_DSA_87_SIGNATURE_BYTES: usize = 4_627;

/// NSA CNSA 2.0 (CNSS Policy 15) software/firmware acquisition gate date.
pub const CNSA_2_0_ACQUISITION_GATE_DATE: &str = "2027-01-01";
/// NSA CNSA 2.0 (CNSS Policy 15) legacy retirement date (2030-12-31T23:59:59Z).
pub const CNSA_2_0_LEGACY_RETIREMENT_DATE: &str = "2030-12-31";
/// Unix timestamp ceiling for CNSA 2.0 legacy retirement / NIST IR 8547 deprecation.
pub const CNSA_2_0_LEGACY_RETIREMENT_UNIX_SECONDS: u64 = 1_924_991_999;
/// NSA CNSA 2.0 (CNSS Policy 15) operational mandate date.
pub const CNSA_2_0_OPERATIONAL_MANDATE_DATE: &str = "2031-12-31";
/// NIST IR 8547 (final Oct 2026) classical public-key deprecation cutoff date.
pub const NIST_IR_8547_CLASSICAL_DEPRECATION_DATE: &str = "2030-12-31";
/// NIST IR 8547 (final Oct 2026) classical public-key disallowance cutoff date.
pub const NIST_IR_8547_CLASSICAL_DISALLOWANCE_DATE: &str = "2035-12-31";
/// Earliest valid Unix timestamp for a FIPS 204 ML-DSA-87 signature (2024-08-13T00:00:00Z).
pub const FIPS_204_PUBLICATION_UNIX_SECONDS: u64 = 1_723_507_200;
/// NSA CNSA 2.0 minimum transport protocol baseline (informative; verification stays offline).
pub const CNSA_2_0_MINIMUM_TRANSPORT_PROTOCOL: &str = "TLS 1.3";

/// Reference late-2026 cryptographic transition schedule and upstream readiness summary.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StandardsTransitionSchedule {
    /// NSA CNSA 2.0 acquisition gate (`2027-01-01`).
    pub cnsa_2_0_acquisition_gate: &'static str,
    /// NSA CNSA 2.0 legacy retirement cutoff (`2030-12-31`).
    pub cnsa_2_0_legacy_retirement: &'static str,
    /// NSA CNSA 2.0 operational mandate (`2031-12-31`).
    pub cnsa_2_0_operational_mandate: &'static str,
    /// NIST IR 8547 classical public-key deprecation cutoff (`2030-12-31`).
    pub nist_ir_8547_classical_deprecation: &'static str,
    /// NIST IR 8547 classical public-key disallowance cutoff (`2035-12-31`).
    pub nist_ir_8547_classical_disallowance: &'static str,
    /// Prospective FIPS 204 public key byte length (`2_592`).
    pub ml_dsa_87_public_key_bytes: usize,
    /// Prospective FIPS 204 signature byte length (`4_627`).
    pub ml_dsa_87_signature_bytes: usize,
    /// CNSA 2.0 minimum transport protocol (`"TLS 1.3"`).
    pub minimum_transport_protocol: &'static str,
    /// Whether this offline build includes native pure-Rust FIPS 204 ML-DSA-87 verification.
    pub native_ml_dsa_87_verifier_available: bool,
    /// Explicit non-claim: this pure-Rust verifier is not a NIST FIPS 140-3 validated module.
    pub fips_validation_claimed: bool,
    /// Whether official retained Rust/Alpine release channels publish FIPS 204 ML-DSA-87 signatures.
    pub upstream_pq_source_signing_available: bool,
}

/// Returns the fixed late-2026 CNSA 2.0 and NIST IR 8547 transition schedule.
#[must_use]
pub const fn standards_transition_schedule() -> StandardsTransitionSchedule {
    StandardsTransitionSchedule {
        cnsa_2_0_acquisition_gate: CNSA_2_0_ACQUISITION_GATE_DATE,
        cnsa_2_0_legacy_retirement: CNSA_2_0_LEGACY_RETIREMENT_DATE,
        cnsa_2_0_operational_mandate: CNSA_2_0_OPERATIONAL_MANDATE_DATE,
        nist_ir_8547_classical_deprecation: NIST_IR_8547_CLASSICAL_DEPRECATION_DATE,
        nist_ir_8547_classical_disallowance: NIST_IR_8547_CLASSICAL_DISALLOWANCE_DATE,
        ml_dsa_87_public_key_bytes: ML_DSA_87_PUBLIC_KEY_BYTES,
        ml_dsa_87_signature_bytes: ML_DSA_87_SIGNATURE_BYTES,
        minimum_transport_protocol: CNSA_2_0_MINIMUM_TRANSPORT_PROTOCOL,
        native_ml_dsa_87_verifier_available: true,
        fips_validation_claimed: false,
        upstream_pq_source_signing_available: false,
    }
}

/// Closed vocabulary of signature suites supported in retained-source provenance records.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SignatureSuite {
    /// Historical `OpenPGP` v4 detached RSA/SHA-512 signature (classical).
    OpenpgpRsaV4Historical,
    /// Historical Alpine APK v2 embedded RSA PKCS#1 v1.5 / SHA-1 signature (classical).
    RsaPkcs1Sha1AlpineHistorical,
    /// Prospective NIST FIPS 204 ML-DSA-87 post-quantum signature (CNSA 2.0).
    #[serde(rename = "ml_dsa_87_fips204_prospective")]
    MlDsa87Fips204Prospective,
}

impl SignatureSuite {
    /// Returns the canonical snake-case wire identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::OpenpgpRsaV4Historical => "openpgp_rsa_v4_historical",
            Self::RsaPkcs1Sha1AlpineHistorical => "rsa_pkcs1_sha1_alpine_historical",
            Self::MlDsa87Fips204Prospective => "ml_dsa_87_fips204_prospective",
        }
    }

    /// Reports whether this suite is a classical historical algorithm.
    #[must_use]
    pub const fn is_historical_classical(self) -> bool {
        matches!(
            self,
            Self::OpenpgpRsaV4Historical | Self::RsaPkcs1Sha1AlpineHistorical
        )
    }

    /// Reports whether this suite is a prospective post-quantum algorithm.
    #[must_use]
    pub const fn is_post_quantum(self) -> bool {
        matches!(self, Self::MlDsa87Fips204Prospective)
    }

    /// Returns the required key-fingerprint scheme for this suite.
    #[must_use]
    pub const fn expected_fingerprint_scheme(self) -> KeyFingerprintScheme {
        match self {
            Self::OpenpgpRsaV4Historical => KeyFingerprintScheme::OpenpgpV4Sha1,
            Self::RsaPkcs1Sha1AlpineHistorical => KeyFingerprintScheme::SpkiDerSha256,
            Self::MlDsa87Fips204Prospective => KeyFingerprintScheme::MlDsa87RawSha384,
        }
    }

    /// Returns the required timestamp evidence kind for this suite.
    #[must_use]
    pub const fn expected_date_evidence_kind(self) -> DateEvidenceKind {
        match self {
            Self::OpenpgpRsaV4Historical => DateEvidenceKind::OpenpgpSignatureCreation,
            Self::RsaPkcs1Sha1AlpineHistorical => DateEvidenceKind::AlpineApkBuildDate,
            Self::MlDsa87Fips204Prospective => DateEvidenceKind::ProspectivePqSignatureTimestamp,
        }
    }
}

/// Versioned verification authority profile separating historical classical retention
/// from prospective CNSA 2.0 post-quantum compliance.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub enum VerificationAuthorityProfile {
    /// Version 1 historical classical policy for retained upstream evidence.
    #[serde(rename = "historical_classical_retained_v1")]
    HistoricalClassicalRetainedV1,
    /// Version 1 prospective CNSA 2.0 / FIPS 204 post-quantum compliance policy.
    #[serde(rename = "prospective_cnsa_2_0_pq_v1")]
    ProspectiveCnsa20PqV1,
}

impl VerificationAuthorityProfile {
    /// Returns the canonical wire identifier for this authority profile.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::HistoricalClassicalRetainedV1 => "historical_classical_retained_v1",
            Self::ProspectiveCnsa20PqV1 => "prospective_cnsa_2_0_pq_v1",
        }
    }

    /// Returns the exact integer policy version bound to this authority profile.
    #[must_use]
    pub const fn policy_version(self) -> u32 {
        match self {
            Self::HistoricalClassicalRetainedV1 | Self::ProspectiveCnsa20PqV1 => 1,
        }
    }

    /// Reports whether this authority profile admits the given signature suite.
    #[must_use]
    pub const fn admits_suite(self, suite: SignatureSuite) -> bool {
        match self {
            Self::HistoricalClassicalRetainedV1 => suite.is_historical_classical(),
            Self::ProspectiveCnsa20PqV1 => suite.is_post_quantum(),
        }
    }

    /// Returns the sole valid compliance standing for records under this profile.
    #[must_use]
    pub const fn expected_standing(self) -> ProvenancePolicyStanding {
        match self {
            Self::HistoricalClassicalRetainedV1 => {
                ProvenancePolicyStanding::HistoricalClassicalAcceptedNotPq
            }
            Self::ProspectiveCnsa20PqV1 => ProvenancePolicyStanding::ProspectivePqCompliant,
        }
    }
}

/// Explicit policy standing distinguishing historical classical retention from
/// prospective post-quantum compliance.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProvenancePolicyStanding {
    /// Accepted only as historical classical retained evidence; NOT PQ-compliant.
    HistoricalClassicalAcceptedNotPq,
    /// Prospective FIPS 204 ML-DSA-87 compliance under CNSA 2.0 policy.
    ProspectivePqCompliant,
}

/// Scheme identifying how a signing key fingerprint is derived and formatted.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyFingerprintScheme {
    /// `OpenPGP` v4 20-byte SHA-1 fingerprint (40 uppercase hex characters).
    OpenpgpV4Sha1,
    /// Canonical DER `SubjectPublicKeyInfo` SHA-256 digest (64 lowercase hex characters).
    SpkiDerSha256,
    /// Raw 2,592-byte FIPS 204 ML-DSA-87 public key SHA-384 digest (96 lowercase hex characters).
    #[serde(rename = "ml_dsa_87_raw_sha384")]
    MlDsa87RawSha384,
}

/// Origin of the preserved date evidence bound into a provenance record.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DateEvidenceKind {
    /// Authenticated creation subpacket inside a detached `OpenPGP` v4 signature.
    OpenpgpSignatureCreation,
    /// Authenticated `builddate` field inside an RSA-signed Alpine APK control stream.
    AlpineApkBuildDate,
    /// Authenticated signing timestamp bound to a prospective PQ signature record.
    ProspectivePqSignatureTimestamp,
}

/// Immutable multi-algorithm cryptographic digests (`sha256`, `sha384`, `sha512`)
/// binding exact retained source bytes across current and CNSA 2.0 hash suites.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RetainedSourceDigests {
    sha256: String,
    sha384: String,
    sha512: String,
}

impl RetainedSourceDigests {
    /// Computes exact lowercase hex `sha256`, `sha384`, and `sha512` digests over `bytes`.
    #[must_use]
    pub fn from_bytes(bytes: &[u8]) -> Self {
        Self {
            sha256: lowercase_hex(&Sha256::digest(bytes)),
            sha384: lowercase_hex(&Sha384::digest(bytes)),
            sha512: lowercase_hex(&Sha512::digest(bytes)),
        }
    }

    /// Constructs a validated multi-digest bundle from caller-supplied hex strings.
    ///
    /// # Errors
    ///
    /// Returns [`RetainedSourceProvenanceError::DigestMismatch`] if any digest
    /// has the wrong byte width or non-lowercase-hex characters.
    pub fn from_hex(
        sha256: impl Into<String>,
        sha384: impl Into<String>,
        sha512: impl Into<String>,
    ) -> Result<Self, RetainedSourceProvenanceError> {
        let digests = Self {
            sha256: sha256.into(),
            sha384: sha384.into(),
            sha512: sha512.into(),
        };
        digests.validate_format()?;
        Ok(digests)
    }

    /// Returns the 64-character lowercase hex SHA-256 digest.
    #[must_use]
    pub fn sha256(&self) -> &str {
        &self.sha256
    }

    /// Returns the 96-character lowercase hex SHA-384 digest (CNSA 2.0).
    #[must_use]
    pub fn sha384(&self) -> &str {
        &self.sha384
    }

    /// Returns the 128-character lowercase hex SHA-512 digest (CNSA 2.0).
    #[must_use]
    pub fn sha512(&self) -> &str {
        &self.sha512
    }

    /// Validates canonical lowercase hex encoding for all three digests.
    ///
    /// # Errors
    ///
    /// Returns [`RetainedSourceProvenanceError::DigestMismatch`] on malformed hex.
    pub fn validate_format(&self) -> Result<(), RetainedSourceProvenanceError> {
        if !is_lowercase_hex(&self.sha256, 64)
            || !is_lowercase_hex(&self.sha384, 96)
            || !is_lowercase_hex(&self.sha512, 128)
        {
            return Err(RetainedSourceProvenanceError::DigestMismatch);
        }
        Ok(())
    }

    /// Verifies that `bytes` match all three recorded digests independently.
    ///
    /// # Errors
    ///
    /// Returns [`RetainedSourceProvenanceError::DigestMismatch`] when `sha256`,
    /// `sha384`, or `sha512` disagrees with `bytes`.
    pub fn verify_bytes(&self, bytes: &[u8]) -> Result<(), RetainedSourceProvenanceError> {
        self.validate_format()?;
        let actual = Self::from_bytes(bytes);
        if self.sha256 != actual.sha256
            || self.sha384 != actual.sha384
            || self.sha512 != actual.sha512
        {
            return Err(RetainedSourceProvenanceError::DigestMismatch);
        }
        Ok(())
    }
}

/// Exact immutable source edition metadata bound by a provenance record.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RetainedSourceEdition {
    /// Exact immutable byte length of the bound source artifact.
    pub byte_size: u64,
    /// Human-readable upstream component name.
    pub component_name: String,
    /// Exact upstream version, release, or edition string.
    pub edition: String,
    /// Portable relative path within the frozen source-build closure.
    pub relative_path: String,
    /// Immutable upstream source locator.
    pub source_locator: String,
}

/// Verified signing key fingerprint and trust-root identity.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct VerifiedKeyIdentity {
    /// Verified fingerprint formatted per `scheme`.
    pub fingerprint: String,
    /// Optional 16-character uppercase `OpenPGP` v4 key ID (required for `OpenPGP` v4, absent otherwise).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key_id: Option<String>,
    /// Fingerprint derivation and encoding scheme.
    pub scheme: KeyFingerprintScheme,
    /// Portable path to the pinned trust-root material in the closure.
    pub trust_root_path: String,
}

/// Preserved historical or signing timestamp evidence (never falsified).
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SourceDateEvidence {
    /// Canonical UTC calendar date (`YYYY-MM-DD`) derived from `unix_seconds`.
    pub iso8601_date: String,
    /// Exact source of this timestamp.
    pub kind: DateEvidenceKind,
    /// Exact Unix timestamp in seconds since 1970-01-01T00:00:00Z.
    pub unix_seconds: u64,
}

/// Versioned, algorithm-agile provenance record for one retained runtime-source artifact.
///
/// Field names are kept in exact lexicographic order so canonical serialization
/// matches deterministic JSON key ordering.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RetainedSourceProvenanceRecord {
    /// Exact policy version bound to `authority_profile`.
    pub authority_policy_version: u32,
    /// Authority profile governing this verification record.
    pub authority_profile: VerificationAuthorityProfile,
    /// Explicit policy standing (historical classical vs prospective PQ).
    pub compliance_standing: ProvenancePolicyStanding,
    /// Exact preserved historical or signing date evidence.
    pub date_evidence: SourceDateEvidence,
    /// Multi-algorithm immutable digests (`sha256`, `sha384`, `sha512`).
    pub digests: RetainedSourceDigests,
    /// Verified signing key identity and trust-anchor fingerprint.
    pub key_identity: VerifiedKeyIdentity,
    /// Schema version (`1`).
    pub schema_version: u32,
    /// Cryptographic signature suite bound to this record.
    pub signature_suite: SignatureSuite,
    /// Exact immutable source edition metadata.
    pub source_edition: RetainedSourceEdition,
}

/// Result of evaluating a provenance record against a target authority profile.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProvenancePolicyDecision {
    /// Authority profile requested by the evaluator.
    pub evaluated_profile: VerificationAuthorityProfile,
    /// Compliance standing established under that profile.
    pub compliance_standing: ProvenancePolicyStanding,
    /// Whether the record satisfies CNSA 2.0 post-quantum signing requirements.
    pub post_quantum_compliant: bool,
    /// Explicit non-claim: FIPS 140-3 module validation is never claimed.
    pub fips_validation_claimed: bool,
    /// Cutoff date before which independently rooted PQ trust renewal is required (`None` if PQ).
    pub renewal_required_before: Option<&'static str>,
}

/// Fail-closed error taxonomy for algorithm-agile retained-source provenance.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum RetainedSourceProvenanceError {
    /// Encoded provenance record is empty or exceeds the hard byte ceiling.
    #[error("retained-source provenance record exceeds size limits")]
    RecordSizeLimit,
    /// Encoded JSON is malformed, noncanonical, or contains duplicate/unknown fields.
    #[error("retained-source provenance record is malformed or noncanonical")]
    MalformedRecord,
    /// Provenance schema version is missing or unsupported.
    #[error("retained-source provenance schema version is unsupported")]
    UnsupportedSchemaVersion,
    /// Authority profile or policy version is missing, unknown, or unsupported.
    #[error("retained-source provenance authority profile is missing or unknown")]
    UnknownAuthorityProfile,
    /// Signature suite is missing or unknown.
    #[error("retained-source provenance signature suite is missing or unknown")]
    UnknownSignatureSuite,
    /// Signature suite violates the selected authority profile (for example,
    /// presenting historical classical RSA under a prospective PQ policy).
    #[error("retained-source provenance suite violates authority profile (algorithm downgrade)")]
    AlgorithmDowngrade,
    /// Compliance standing contradicts the authority profile or signature suite.
    #[error("retained-source provenance compliance standing contradicts authority profile")]
    ComplianceStandingMismatch,
    /// Source edition metadata is empty, contains disallowed controls, or disagrees with byte size.
    #[error("retained-source provenance source edition metadata is invalid")]
    InvalidSourceEdition,
    /// One or more digests (`sha256`, `sha384`, `sha512`) are malformed or disagree with source bytes.
    #[error("retained-source provenance digest does not match immutable bytes")]
    DigestMismatch,
    /// Trust root material or key fingerprint is malformed, mismatched, or uses the wrong scheme.
    #[error("retained-source provenance trust root or key fingerprint does not match")]
    TrustRootMismatch,
    /// Preserved date evidence is malformed, inconsistent, out of bounds, or tampered.
    #[error("retained-source provenance timestamp evidence is invalid or tampered")]
    TimestampTampered,
    /// Offline cryptographic signature verification failed.
    #[error("retained-source provenance signature verification failed")]
    SignatureVerificationFailed,
    /// Prospective FIPS 204 ML-DSA-87 public key or signature envelope length is malformed.
    #[error("prospective ML-DSA-87 key or signature envelope length is malformed")]
    MalformedPqEnvelope,
    /// RFC 10073 section 9.3 key separation was violated across suites or distinct roles.
    #[error("retained-source provenance violated RFC 10073 section 9.3 key separation")]
    KeySeparationViolation,
    /// Reserved variant when a build lacks a prospective PQ verifier.
    #[error("prospective ML-DSA-87 cryptographic verifier is unavailable in this build")]
    ProspectivePqVerifierUnavailable,
}

impl RetainedSourceProvenanceRecord {
    /// Parses and strictly validates one canonical JSON provenance record.
    ///
    /// # Errors
    ///
    /// Returns [`RetainedSourceProvenanceError`] for size excess, duplicate keys,
    /// unknown fields, noncanonical formatting, missing/unknown suite or profile,
    /// algorithm downgrade, compliance relabeling, malformed digests, malformed
    /// key identity, or tampered date evidence.
    pub fn parse_canonical(bytes: &[u8]) -> Result<Self, RetainedSourceProvenanceError> {
        parse::parse_canonical_record(bytes)
    }

    /// Validates all structural, policy, digest-format, key-format, and date invariants.
    ///
    /// # Errors
    ///
    /// Returns [`RetainedSourceProvenanceError`] if any invariant is violated.
    pub fn validate_structure(&self) -> Result<(), RetainedSourceProvenanceError> {
        parse::validate_record_structure(self)
    }

    /// Serializes this validated record as canonical compact JSON.
    ///
    /// # Errors
    ///
    /// Returns [`RetainedSourceProvenanceError`] if record validation fails or
    /// the serialized record exceeds [`MAXIMUM_PROVENANCE_RECORD_BYTES`].
    pub fn to_canonical_json(&self) -> Result<Vec<u8>, RetainedSourceProvenanceError> {
        parse::serialize_canonical_record(self)
    }

    /// Computes the domain-separated SHA-256 identity digest of this canonical record.
    ///
    /// # Errors
    ///
    /// Returns [`RetainedSourceProvenanceError`] if record validation fails.
    pub fn canonical_digest(&self) -> Result<Digest, RetainedSourceProvenanceError> {
        let canonical = self.to_canonical_json()?;
        let mut hasher = Sha256::new();
        hasher.update(b"retained-program-upstream/provenance-record/v1");
        hasher.update(
            u64::try_from(canonical.len())
                .unwrap_or(u64::MAX)
                .to_be_bytes(),
        );
        hasher.update(&canonical);
        Digest::from_sha256_digest(hasher.finalize())
            .map_err(|_| RetainedSourceProvenanceError::MalformedRecord)
    }

    /// Evaluates whether this record satisfies `required_profile` without
    /// relabeling historical classical evidence as prospective PQ compliance.
    ///
    /// # Errors
    ///
    /// Returns [`RetainedSourceProvenanceError::AlgorithmDowngrade`] when a
    /// historical classical record is presented against
    /// [`VerificationAuthorityProfile::ProspectiveCnsa20PqV1`] or when profiles
    /// do not match.
    pub fn evaluate_policy(
        &self,
        required_profile: VerificationAuthorityProfile,
    ) -> Result<ProvenancePolicyDecision, RetainedSourceProvenanceError> {
        self.validate_structure()?;
        if self.authority_profile != required_profile
            || !required_profile.admits_suite(self.signature_suite)
        {
            return Err(RetainedSourceProvenanceError::AlgorithmDowngrade);
        }
        Ok(ProvenancePolicyDecision {
            evaluated_profile: required_profile,
            compliance_standing: self.compliance_standing,
            post_quantum_compliant: matches!(
                self.compliance_standing,
                ProvenancePolicyStanding::ProspectivePqCompliant
            ),
            fips_validation_claimed: false,
            renewal_required_before: match self.compliance_standing {
                ProvenancePolicyStanding::HistoricalClassicalAcceptedNotPq => {
                    Some(CNSA_2_0_LEGACY_RETIREMENT_DATE)
                }
                ProvenancePolicyStanding::ProspectivePqCompliant => None,
            },
        })
    }
}

fn lowercase_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut result = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        result.push(char::from(HEX[usize::from(byte >> 4)]));
        result.push(char::from(HEX[usize::from(byte & 0x0f)]));
    }
    result
}

fn is_lowercase_hex(text: &str, expected_len: usize) -> bool {
    text.len() == expected_len
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
}

fn is_uppercase_hex(text: &str, expected_len: usize) -> bool {
    text.len() == expected_len
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'A'..=b'F'))
}

fn sha384_hex(bytes: &[u8]) -> String {
    lowercase_hex(&Sha384::digest(bytes))
}
