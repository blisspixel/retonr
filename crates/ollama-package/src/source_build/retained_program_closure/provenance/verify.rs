use rewrite_types::Digest;

use super::{
    DateEvidenceKind, KeyFingerprintScheme, ML_DSA_87_PUBLIC_KEY_BYTES, ML_DSA_87_SIGNATURE_BYTES,
    ProvenancePolicyDecision, ProvenancePolicyStanding, RETAINED_SOURCE_PROVENANCE_SCHEMA_VERSION,
    RetainedSourceDigests, RetainedSourceEdition, RetainedSourceProvenanceError,
    RetainedSourceProvenanceRecord, SignatureSuite, SourceDateEvidence,
    VerificationAuthorityProfile, VerifiedKeyIdentity, parse::unix_seconds_to_utc_date, sha384_hex,
};
use crate::source_build::retained_program_closure::{
    alpine_apk, member,
    signature::{
        self, DerVerificationFailure, OpenPgpProvenanceExpectation, OpenPgpProvenanceFailure,
    },
};

/// Public key source for offline Alpine APK RSA-SHA1 verification.
#[derive(Clone, Copy, Debug)]
pub enum AlpinePublicKeyMaterial<'a> {
    /// Raw PEM-encoded SPKI RSA public key bytes.
    PublicKeyPem(&'a [u8]),
    /// Authenticated Alpine minirootfs `.tar.gz` containing the pinned APK signing key.
    MinirootfsTarGz(&'a [u8]),
}

/// Offline caller-supplied bytes for cryptographic verification of a provenance record.
#[derive(Clone, Copy, Debug)]
pub enum ProvenanceVerificationInput<'a> {
    /// Detached `OpenPGP` v4 RSA/SHA-512 verification against immutable source bytes.
    OpenPgpDetached {
        /// Exact immutable source artifact bytes.
        source_bytes: &'a [u8],
        /// Armored `OpenPGP` trust-root certificate bytes.
        trust_root_armor: &'a [u8],
        /// Armored `OpenPGP` detached signature bytes.
        signature_armor: &'a [u8],
        /// Optional required `OpenPGP` key armor header line.
        expected_key_armor_header: Option<&'a [u8]>,
        /// Optional exact issuer fingerprint subpacket count.
        expected_issuer_fingerprint_count: Option<usize>,
    },
    /// Embedded Alpine APK v2 RSA/SHA-1 verification against immutable package bytes.
    AlpineApkEmbedded {
        /// Exact immutable APK package bytes covered by the record's multi-digests.
        package_bytes: &'a [u8],
        /// Pinned RSA public key PEM or minirootfs carrying the key.
        public_key: AlpinePublicKeyMaterial<'a>,
        /// Exact RSA-signed control gzip segment bytes.
        signed_control_bytes: &'a [u8],
        /// Raw detached RSA signature bytes extracted from the APK signature segment.
        signature_bytes: &'a [u8],
        /// Authenticated `builddate` Unix timestamp parsed from `.PKGINFO`.
        authenticated_build_date_unix: u64,
    },
    /// Prospective NIST FIPS 204 ML-DSA-87 verification input.
    ProspectiveMlDsa87 {
        /// Exact immutable source artifact bytes.
        source_bytes: &'a [u8],
        /// Raw FIPS 204 ML-DSA-87 public key bytes (must be exactly 2,592 bytes).
        public_key_bytes: &'a [u8],
        /// Raw FIPS 204 ML-DSA-87 signature bytes (must be exactly 4,627 bytes).
        signature_bytes: &'a [u8],
        /// Optional exact expected signing timestamp in Unix seconds.
        expected_timestamp_unix: Option<u64>,
    },
}

/// Inert offline verification result binding one provenance record to its
/// canonical digest and authority-profile decision.
///
/// This value grants no build, execution, review, or runtime-admission authority.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VerifiedRetainedSourceProvenance {
    record: RetainedSourceProvenanceRecord,
    record_digest: Digest,
    policy_decision: ProvenancePolicyDecision,
}

impl VerifiedRetainedSourceProvenance {
    /// Returns the verified versioned provenance record.
    #[must_use]
    pub const fn record(&self) -> &RetainedSourceProvenanceRecord {
        &self.record
    }

    /// Returns the domain-separated canonical SHA-256 digest of the verified record.
    #[must_use]
    pub const fn record_digest(&self) -> &Digest {
        &self.record_digest
    }

    /// Returns the explicit policy standing decision for the record's authority profile.
    #[must_use]
    pub const fn policy_decision(&self) -> ProvenancePolicyDecision {
        self.policy_decision
    }
}

/// Offline fail-closed verifier for one algorithm-agile retained-source provenance record.
///
/// Performs zero network access and grants no runtime or build authority.
/// Historical classical suites run real offline cryptographic verification.
/// Prospective FIPS 204 ML-DSA-87 records enforce strict digest, timestamp,
/// envelope-length (2,592-byte public key, 4,627-byte signature), and SHA-384
/// key-fingerprint checks, then fail closed with
/// [`RetainedSourceProvenanceError::ProspectivePqVerifierUnavailable`] until a
/// pinned FIPS 204 verifier and independently rooted upstream PQ trust anchor
/// are admitted.
///
/// # Errors
///
/// Returns [`RetainedSourceProvenanceError`] on any structural, policy,
/// downgrade, digest, trust-root, timestamp, envelope, or cryptographic failure.
pub fn verify_retained_source_provenance(
    record: &RetainedSourceProvenanceRecord,
    input: ProvenanceVerificationInput<'_>,
) -> Result<VerifiedRetainedSourceProvenance, RetainedSourceProvenanceError> {
    let policy_decision = record.evaluate_policy(record.authority_profile)?;

    match (record.signature_suite, input) {
        (
            SignatureSuite::OpenpgpRsaV4Historical,
            ProvenanceVerificationInput::OpenPgpDetached {
                source_bytes,
                trust_root_armor,
                signature_armor,
                expected_key_armor_header,
                expected_issuer_fingerprint_count,
            },
        ) => verify_openpgp_detached(
            record,
            source_bytes,
            trust_root_armor,
            signature_armor,
            expected_key_armor_header,
            expected_issuer_fingerprint_count,
        )?,
        (
            SignatureSuite::RsaPkcs1Sha1AlpineHistorical,
            ProvenanceVerificationInput::AlpineApkEmbedded {
                package_bytes,
                public_key,
                signed_control_bytes,
                signature_bytes,
                authenticated_build_date_unix,
            },
        ) => verify_alpine_apk_embedded(
            record,
            package_bytes,
            public_key,
            signed_control_bytes,
            signature_bytes,
            authenticated_build_date_unix,
        )?,
        (
            SignatureSuite::MlDsa87Fips204Prospective,
            ProvenanceVerificationInput::ProspectiveMlDsa87 {
                source_bytes,
                public_key_bytes,
                signature_bytes,
                expected_timestamp_unix,
            },
        ) => {
            verify_prospective_ml_dsa_87(
                record,
                source_bytes,
                public_key_bytes,
                signature_bytes,
                expected_timestamp_unix,
            )?;
        }
        _ => return Err(RetainedSourceProvenanceError::AlgorithmDowngrade),
    }

    let record_digest = record.canonical_digest()?;
    Ok(VerifiedRetainedSourceProvenance {
        record: record.clone(),
        record_digest,
        policy_decision,
    })
}

fn verify_openpgp_detached(
    record: &RetainedSourceProvenanceRecord,
    source_bytes: &[u8],
    trust_root_armor: &[u8],
    signature_armor: &[u8],
    expected_key_armor_header: Option<&[u8]>,
    expected_issuer_fingerprint_count: Option<usize>,
) -> Result<(), RetainedSourceProvenanceError> {
    verify_immutable_source_bytes(record, source_bytes)?;
    let key_id = record
        .key_identity
        .key_id
        .as_deref()
        .ok_or(RetainedSourceProvenanceError::TrustRootMismatch)?;
    signature::verify_openpgp_for_provenance(
        trust_root_armor,
        signature_armor,
        source_bytes,
        OpenPgpProvenanceExpectation {
            fingerprint: &record.key_identity.fingerprint,
            key_id,
            created: record.date_evidence.unix_seconds,
            issuer_fingerprint_count: expected_issuer_fingerprint_count,
            key_armor_header: expected_key_armor_header,
        },
    )
    .map_err(map_openpgp_failure)
}

fn verify_alpine_apk_embedded(
    record: &RetainedSourceProvenanceRecord,
    package_bytes: &[u8],
    public_key: AlpinePublicKeyMaterial<'_>,
    signed_control_bytes: &[u8],
    signature_bytes: &[u8],
    authenticated_build_date_unix: u64,
) -> Result<(), RetainedSourceProvenanceError> {
    verify_immutable_source_bytes(record, package_bytes)?;
    if authenticated_build_date_unix != record.date_evidence.unix_seconds {
        return Err(RetainedSourceProvenanceError::TimestampTampered);
    }
    let pem_owned;
    let pem_bytes = match public_key {
        AlpinePublicKeyMaterial::PublicKeyPem(pem) => pem,
        AlpinePublicKeyMaterial::MinirootfsTarGz(rootfs) => {
            pem_owned = alpine_apk::extract_alpine_root_key_pem(rootfs)
                .map_err(|_| RetainedSourceProvenanceError::TrustRootMismatch)?;
            &pem_owned
        }
    };
    let verified_spki_sha256 =
        signature::verify_rsa_sha1_for_provenance(pem_bytes, signed_control_bytes, signature_bytes)
            .map_err(|err| match err {
                DerVerificationFailure::InvalidPublicKey => {
                    RetainedSourceProvenanceError::TrustRootMismatch
                }
                DerVerificationFailure::InvalidSignature => {
                    RetainedSourceProvenanceError::SignatureVerificationFailed
                }
            })?;
    if verified_spki_sha256 != record.key_identity.fingerprint {
        return Err(RetainedSourceProvenanceError::TrustRootMismatch);
    }
    Ok(())
}

fn verify_prospective_ml_dsa_87(
    record: &RetainedSourceProvenanceRecord,
    source_bytes: &[u8],
    public_key_bytes: &[u8],
    signature_bytes: &[u8],
    expected_timestamp_unix: Option<u64>,
) -> Result<(), RetainedSourceProvenanceError> {
    verify_immutable_source_bytes(record, source_bytes)?;
    if let Some(expected_ts) = expected_timestamp_unix
        && expected_ts != record.date_evidence.unix_seconds
    {
        return Err(RetainedSourceProvenanceError::TimestampTampered);
    }
    if public_key_bytes.len() != ML_DSA_87_PUBLIC_KEY_BYTES
        || signature_bytes.len() != ML_DSA_87_SIGNATURE_BYTES
    {
        return Err(RetainedSourceProvenanceError::MalformedPqEnvelope);
    }
    if sha384_hex(public_key_bytes) != record.key_identity.fingerprint {
        return Err(RetainedSourceProvenanceError::TrustRootMismatch);
    }
    Err(RetainedSourceProvenanceError::ProspectivePqVerifierUnavailable)
}

fn verify_immutable_source_bytes(
    record: &RetainedSourceProvenanceRecord,
    source_bytes: &[u8],
) -> Result<(), RetainedSourceProvenanceError> {
    let actual_size = u64::try_from(source_bytes.len())
        .map_err(|_| RetainedSourceProvenanceError::InvalidSourceEdition)?;
    if actual_size != record.source_edition.byte_size {
        return Err(RetainedSourceProvenanceError::DigestMismatch);
    }
    record.digests.verify_bytes(source_bytes)
}

const fn map_openpgp_failure(failure: OpenPgpProvenanceFailure) -> RetainedSourceProvenanceError {
    match failure {
        OpenPgpProvenanceFailure::InvalidTrustRoot => {
            RetainedSourceProvenanceError::TrustRootMismatch
        }
        OpenPgpProvenanceFailure::TimestampMismatch => {
            RetainedSourceProvenanceError::TimestampTampered
        }
        OpenPgpProvenanceFailure::InvalidSignature => {
            RetainedSourceProvenanceError::SignatureVerificationFailed
        }
    }
}

pub(in crate::source_build::retained_program_closure) struct ProductionHistoricalInputs<'a> {
    pub(in crate::source_build::retained_program_closure) rust_channel: &'a [u8],
    pub(in crate::source_build::retained_program_closure) alpine_minirootfs: &'a [u8],
    pub(in crate::source_build::retained_program_closure) alpine_libgcc: &'a [u8],
    pub(in crate::source_build::retained_program_closure) alpine_libgcc_spki_sha256: String,
    pub(in crate::source_build::retained_program_closure) alpine_busybox: &'a [u8],
    pub(in crate::source_build::retained_program_closure) alpine_busybox_spki_sha256: String,
}

pub(in crate::source_build::retained_program_closure) fn build_production_historical_provenance(
    inputs: ProductionHistoricalInputs<'_>,
) -> Result<Vec<RetainedSourceProvenanceRecord>, RetainedSourceProvenanceError> {
    let records = vec![
        build_historical_record(
            SignatureSuite::OpenpgpRsaV4Historical,
            RetainedSourceEdition {
                byte_size: u64::try_from(inputs.rust_channel.len())
                    .map_err(|_| RetainedSourceProvenanceError::InvalidSourceEdition)?,
                component_name: "Rust channel manifest".to_owned(),
                edition: "1.97.1".to_owned(),
                relative_path: member::RUST_CHANNEL.to_owned(),
                source_locator: "https://static.rust-lang.org/dist/channel-rust-1.97.1.toml"
                    .to_owned(),
            },
            RetainedSourceDigests::from_bytes(inputs.rust_channel),
            VerifiedKeyIdentity {
                fingerprint: signature::RUST_FINGERPRINT.to_owned(),
                key_id: Some(signature::RUST_KEY_ID.to_owned()),
                scheme: KeyFingerprintScheme::OpenpgpV4Sha1,
                trust_root_path: member::RUST_TRUST_ROOT.to_owned(),
            },
            DateEvidenceKind::OpenpgpSignatureCreation,
            signature::RUST_SIGNATURE_CREATION,
        )?,
        build_historical_record(
            SignatureSuite::OpenpgpRsaV4Historical,
            RetainedSourceEdition {
                byte_size: u64::try_from(inputs.alpine_minirootfs.len())
                    .map_err(|_| RetainedSourceProvenanceError::InvalidSourceEdition)?,
                component_name: "Alpine build-host minirootfs".to_owned(),
                edition: "3.23.3".to_owned(),
                relative_path: member::ALPINE_MINIROOTFS.to_owned(),
                source_locator: "https://dl-cdn.alpinelinux.org/alpine/v3.23/releases/x86_64/alpine-minirootfs-3.23.3-x86_64.tar.gz".to_owned(),
            },
            RetainedSourceDigests::from_bytes(inputs.alpine_minirootfs),
            VerifiedKeyIdentity {
                fingerprint: signature::ALPINE_FINGERPRINT.to_owned(),
                key_id: Some(signature::ALPINE_KEY_ID.to_owned()),
                scheme: KeyFingerprintScheme::OpenpgpV4Sha1,
                trust_root_path: member::ALPINE_TRUST_ROOT.to_owned(),
            },
            DateEvidenceKind::OpenpgpSignatureCreation,
            signature::ALPINE_SIGNATURE_CREATION,
        )?,
        build_historical_record(
            SignatureSuite::RsaPkcs1Sha1AlpineHistorical,
            RetainedSourceEdition {
                byte_size: u64::try_from(inputs.alpine_libgcc.len())
                    .map_err(|_| RetainedSourceProvenanceError::InvalidSourceEdition)?,
                component_name: "Alpine build-host libgcc package".to_owned(),
                edition: "15.2.0-r2".to_owned(),
                relative_path: member::ALPINE_LIBGCC.to_owned(),
                source_locator: "https://dl-cdn.alpinelinux.org/alpine/v3.23/main/x86_64/libgcc-15.2.0-r2.apk".to_owned(),
            },
            RetainedSourceDigests::from_bytes(inputs.alpine_libgcc),
            VerifiedKeyIdentity {
                fingerprint: inputs.alpine_libgcc_spki_sha256,
                key_id: None,
                scheme: KeyFingerprintScheme::SpkiDerSha256,
                trust_root_path: member::ALPINE_MINIROOTFS.to_owned(),
            },
            DateEvidenceKind::AlpineApkBuildDate,
            alpine_apk::LIBGCC_BUILD_DATE,
        )?,
        build_historical_record(
            SignatureSuite::RsaPkcs1Sha1AlpineHistorical,
            RetainedSourceEdition {
                byte_size: u64::try_from(inputs.alpine_busybox.len())
                    .map_err(|_| RetainedSourceProvenanceError::InvalidSourceEdition)?,
                component_name: "Alpine authenticated static BusyBox package".to_owned(),
                edition: "1.37.0-r30".to_owned(),
                relative_path: member::ALPINE_BUSYBOX_APK.to_owned(),
                source_locator: "https://dl-cdn.alpinelinux.org/alpine/v3.23/main/x86_64/busybox-static-1.37.0-r30.apk".to_owned(),
            },
            RetainedSourceDigests::from_bytes(inputs.alpine_busybox),
            VerifiedKeyIdentity {
                fingerprint: inputs.alpine_busybox_spki_sha256,
                key_id: None,
                scheme: KeyFingerprintScheme::SpkiDerSha256,
                trust_root_path: member::ALPINE_MINIROOTFS.to_owned(),
            },
            DateEvidenceKind::AlpineApkBuildDate,
            alpine_apk::BUSYBOX_BUILD_DATE,
        )?,
    ];
    Ok(records)
}

fn build_historical_record(
    signature_suite: SignatureSuite,
    source_edition: RetainedSourceEdition,
    digests: RetainedSourceDigests,
    key_identity: VerifiedKeyIdentity,
    date_kind: DateEvidenceKind,
    unix_seconds: u64,
) -> Result<RetainedSourceProvenanceRecord, RetainedSourceProvenanceError> {
    let record = RetainedSourceProvenanceRecord {
        authority_policy_version: VerificationAuthorityProfile::HistoricalClassicalRetainedV1
            .policy_version(),
        authority_profile: VerificationAuthorityProfile::HistoricalClassicalRetainedV1,
        compliance_standing: ProvenancePolicyStanding::HistoricalClassicalAcceptedNotPq,
        date_evidence: SourceDateEvidence {
            iso8601_date: unix_seconds_to_utc_date(unix_seconds)?,
            kind: date_kind,
            unix_seconds,
        },
        digests,
        key_identity,
        schema_version: RETAINED_SOURCE_PROVENANCE_SCHEMA_VERSION,
        signature_suite,
        source_edition,
    };
    record.validate_structure()?;
    Ok(record)
}
