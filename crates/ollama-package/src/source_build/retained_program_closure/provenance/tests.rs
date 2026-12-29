use std::io::{Cursor, Read};

use flate2::bufread::GzDecoder;

use super::{
    AlpinePublicKeyMaterial, CNSA_2_0_ACQUISITION_GATE_DATE, CNSA_2_0_LEGACY_RETIREMENT_DATE,
    CNSA_2_0_LEGACY_RETIREMENT_UNIX_SECONDS, CNSA_2_0_MINIMUM_TRANSPORT_PROTOCOL,
    CNSA_2_0_OPERATIONAL_MANDATE_DATE, DateEvidenceKind, FIPS_204_PUBLICATION_UNIX_SECONDS,
    KeyFingerprintScheme, ML_DSA_87_PUBLIC_KEY_BYTES, ML_DSA_87_SIGNATURE_BYTES,
    NIST_IR_8547_CLASSICAL_DEPRECATION_DATE, NIST_IR_8547_CLASSICAL_DISALLOWANCE_DATE,
    ProductionHistoricalInputs, ProvenancePolicyStanding, ProvenanceVerificationInput,
    RETAINED_SOURCE_PROVENANCE_SCHEMA_VERSION, RetainedSourceDigests, RetainedSourceEdition,
    RetainedSourceProvenanceError, RetainedSourceProvenanceRecord, SignatureSuite,
    SourceDateEvidence, VerificationAuthorityProfile, VerifiedKeyIdentity,
    build_production_historical_provenance, parse::unix_seconds_to_utc_date, sha384_hex,
    standards_transition_schedule, verify_retained_source_provenance,
};
use crate::source_build::retained_program_closure::{alpine_apk, signature};

mod negative_controls;
mod pq_native;

pub(super) const OPENPGP_KEY: &[u8] = include_bytes!("../signature/fixtures/key.asc");
pub(super) const OPENPGP_SIGNATURE: &[u8] = include_bytes!("../signature/fixtures/signature.asc");
pub(super) const OPENPGP_PAYLOAD: &[u8] = b"deterministic retained-program upstream fixture";
pub(super) const OPENPGP_FINGERPRINT: &str = "F58ED2E654CE90943155556386C0A905F115EC05";
pub(super) const OPENPGP_KEY_ID: &str = "86C0A905F115EC05";
pub(super) const OPENPGP_CREATED: u64 = 1_700_000_000;

pub(super) struct AlpineFixture {
    pub(super) minirootfs: Vec<u8>,
    pub(super) package: Vec<u8>,
    pub(super) public_key_pem: Vec<u8>,
    pub(super) signed_control: Vec<u8>,
    pub(super) signature_bytes: Vec<u8>,
    pub(super) spki_sha256: String,
}

pub(super) fn historical_openpgp_record() -> RetainedSourceProvenanceRecord {
    RetainedSourceProvenanceRecord {
        authority_policy_version: 1,
        authority_profile: VerificationAuthorityProfile::HistoricalClassicalRetainedV1,
        compliance_standing: ProvenancePolicyStanding::HistoricalClassicalAcceptedNotPq,
        date_evidence: SourceDateEvidence {
            iso8601_date: "2023-11-14".to_owned(),
            kind: DateEvidenceKind::OpenpgpSignatureCreation,
            unix_seconds: OPENPGP_CREATED,
        },
        digests: RetainedSourceDigests::from_bytes(OPENPGP_PAYLOAD),
        key_identity: VerifiedKeyIdentity {
            fingerprint: OPENPGP_FINGERPRINT.to_owned(),
            key_id: Some(OPENPGP_KEY_ID.to_owned()),
            scheme: KeyFingerprintScheme::OpenpgpV4Sha1,
            trust_root_path: "fixtures/key.asc".to_owned(),
        },
        schema_version: RETAINED_SOURCE_PROVENANCE_SCHEMA_VERSION,
        signature_suite: SignatureSuite::OpenpgpRsaV4Historical,
        source_edition: RetainedSourceEdition {
            byte_size: u64::try_from(OPENPGP_PAYLOAD.len()).expect("fixture length"),
            component_name: "Deterministic retained source fixture".to_owned(),
            edition: "1.97.1-fixture".to_owned(),
            relative_path: "fixtures/source.txt".to_owned(),
            source_locator: "https://example.invalid/source.txt".to_owned(),
        },
    }
}

pub(super) fn alpine_fixture() -> AlpineFixture {
    let minirootfs = decode_fixture_base64(include_str!("../alpine_apk/fixtures/minirootfs.b64"));
    let package = decode_fixture_base64(include_str!("../alpine_apk/fixtures/package.b64"));
    let public_key_pem = alpine_apk::extract_alpine_root_key_pem(&minirootfs).expect("root key");
    let (sig_end, sig_tar) = decode_gzip(&package);
    let (ctrl_len, _) = decode_gzip(&package[sig_end..]);
    let signed_control = package[sig_end..sig_end + ctrl_len].to_vec();
    let signature_bytes = extract_first_tar_entry(&sig_tar);
    let spki_sha256 = signature::verify_rsa_sha1_for_provenance(
        &public_key_pem,
        &signed_control,
        &signature_bytes,
    )
    .expect("synthetic APK signature verifies");
    AlpineFixture {
        minirootfs,
        package,
        public_key_pem,
        signed_control,
        signature_bytes,
        spki_sha256,
    }
}

pub(super) fn historical_alpine_record(fixture: &AlpineFixture) -> RetainedSourceProvenanceRecord {
    RetainedSourceProvenanceRecord {
        authority_policy_version: 1,
        authority_profile: VerificationAuthorityProfile::HistoricalClassicalRetainedV1,
        compliance_standing: ProvenancePolicyStanding::HistoricalClassicalAcceptedNotPq,
        date_evidence: SourceDateEvidence {
            iso8601_date: "2025-10-30".to_owned(),
            kind: DateEvidenceKind::AlpineApkBuildDate,
            unix_seconds: alpine_apk::LIBGCC_BUILD_DATE,
        },
        digests: RetainedSourceDigests::from_bytes(&fixture.package),
        key_identity: VerifiedKeyIdentity {
            fingerprint: fixture.spki_sha256.clone(),
            key_id: None,
            scheme: KeyFingerprintScheme::SpkiDerSha256,
            trust_root_path: "lineage/host/alpine/alpine-minirootfs-3.23.3-x86_64.tar.gz"
                .to_owned(),
        },
        schema_version: RETAINED_SOURCE_PROVENANCE_SCHEMA_VERSION,
        signature_suite: SignatureSuite::RsaPkcs1Sha1AlpineHistorical,
        source_edition: RetainedSourceEdition {
            byte_size: u64::try_from(fixture.package.len()).expect("fixture apk length"),
            component_name: "Alpine synthetic libgcc package".to_owned(),
            edition: "15.2.0-r2".to_owned(),
            relative_path: "lineage/host/alpine/libgcc-15.2.0-r2.apk".to_owned(),
            source_locator: "https://example.invalid/libgcc-15.2.0-r2.apk".to_owned(),
        },
    }
}

pub(super) fn prospective_ml_dsa_87_record(
    source: &[u8],
    public_key: &[u8],
) -> RetainedSourceProvenanceRecord {
    RetainedSourceProvenanceRecord {
        authority_policy_version: 1,
        authority_profile: VerificationAuthorityProfile::ProspectiveCnsa20PqV1,
        compliance_standing: ProvenancePolicyStanding::ProspectivePqCompliant,
        date_evidence: SourceDateEvidence {
            iso8601_date: "2027-01-01".to_owned(),
            kind: DateEvidenceKind::ProspectivePqSignatureTimestamp,
            unix_seconds: 1_798_761_600,
        },
        digests: RetainedSourceDigests::from_bytes(source),
        key_identity: VerifiedKeyIdentity {
            fingerprint: sha384_hex(public_key),
            key_id: None,
            scheme: KeyFingerprintScheme::MlDsa87RawSha384,
            trust_root_path: "lineage/pq/prospective-ml-dsa-87.pub".to_owned(),
        },
        schema_version: RETAINED_SOURCE_PROVENANCE_SCHEMA_VERSION,
        signature_suite: SignatureSuite::MlDsa87Fips204Prospective,
        source_edition: RetainedSourceEdition {
            byte_size: u64::try_from(source.len()).expect("source len"),
            component_name: "Prospective PQ-signed runtime source".to_owned(),
            edition: "2027.1-prospective".to_owned(),
            relative_path: "lineage/pq/source.tar.gz".to_owned(),
            source_locator: "https://example.invalid/prospective/source.tar.gz".to_owned(),
        },
    }
}

#[test]
fn standards_transition_schedule_pins_late_2026_cnsa_and_nist_milestones() {
    let schedule = standards_transition_schedule();
    assert_eq!(
        schedule.cnsa_2_0_acquisition_gate,
        CNSA_2_0_ACQUISITION_GATE_DATE
    );
    assert_eq!(schedule.cnsa_2_0_acquisition_gate, "2027-01-01");
    assert_eq!(
        schedule.cnsa_2_0_legacy_retirement,
        CNSA_2_0_LEGACY_RETIREMENT_DATE
    );
    assert_eq!(schedule.cnsa_2_0_legacy_retirement, "2030-12-31");
    assert_eq!(
        schedule.cnsa_2_0_operational_mandate,
        CNSA_2_0_OPERATIONAL_MANDATE_DATE
    );
    assert_eq!(schedule.cnsa_2_0_operational_mandate, "2031-12-31");
    assert_eq!(
        schedule.nist_ir_8547_classical_deprecation,
        NIST_IR_8547_CLASSICAL_DEPRECATION_DATE
    );
    assert_eq!(schedule.nist_ir_8547_classical_deprecation, "2030-12-31");
    assert_eq!(
        schedule.nist_ir_8547_classical_disallowance,
        NIST_IR_8547_CLASSICAL_DISALLOWANCE_DATE
    );
    assert_eq!(schedule.nist_ir_8547_classical_disallowance, "2035-12-31");
    assert_eq!(
        schedule.ml_dsa_87_public_key_bytes,
        ML_DSA_87_PUBLIC_KEY_BYTES
    );
    assert_eq!(schedule.ml_dsa_87_public_key_bytes, 2_592);
    assert_eq!(
        schedule.ml_dsa_87_signature_bytes,
        ML_DSA_87_SIGNATURE_BYTES
    );
    assert_eq!(schedule.ml_dsa_87_signature_bytes, 4_627);
    assert_eq!(
        schedule.minimum_transport_protocol,
        CNSA_2_0_MINIMUM_TRANSPORT_PROTOCOL
    );
    assert_eq!(schedule.minimum_transport_protocol, "TLS 1.3");
    assert!(schedule.native_ml_dsa_87_verifier_available);
    assert!(!schedule.fips_validation_claimed);
    assert!(!schedule.upstream_pq_source_signing_available);
}

#[test]
fn unix_seconds_to_utc_date_matches_pinned_historical_and_standards_dates() {
    assert_eq!(
        unix_seconds_to_utc_date(signature::RUST_SIGNATURE_CREATION),
        Ok("2026-07-16".to_owned())
    );
    assert_eq!(
        unix_seconds_to_utc_date(signature::ALPINE_SIGNATURE_CREATION),
        Ok("2026-01-27".to_owned())
    );
    assert_eq!(
        unix_seconds_to_utc_date(alpine_apk::LIBGCC_BUILD_DATE),
        Ok("2025-10-30".to_owned())
    );
    assert_eq!(
        unix_seconds_to_utc_date(alpine_apk::BUSYBOX_BUILD_DATE),
        Ok("2025-12-16".to_owned())
    );
    assert_eq!(
        unix_seconds_to_utc_date(FIPS_204_PUBLICATION_UNIX_SECONDS),
        Ok("2024-08-13".to_owned())
    );
    assert_eq!(
        unix_seconds_to_utc_date(CNSA_2_0_LEGACY_RETIREMENT_UNIX_SECONDS),
        Ok("2030-12-31".to_owned())
    );
    assert_eq!(
        unix_seconds_to_utc_date(OPENPGP_CREATED),
        Ok("2023-11-14".to_owned())
    );
    assert_eq!(
        unix_seconds_to_utc_date(1_835_395_200),
        Ok("2028-02-29".to_owned())
    );
}

#[test]
fn historical_openpgp_rsa_v4_verifies_offline_and_stays_distinct_from_pq() {
    let record = historical_openpgp_record();
    let encoded = record.to_canonical_json().expect("canonical record");
    let reparsed = RetainedSourceProvenanceRecord::parse_canonical(&encoded).expect("reparsed");
    assert_eq!(reparsed, record);
    assert_eq!(reparsed.digests.sha256().len(), 64);
    assert_eq!(reparsed.digests.sha384().len(), 96);
    assert_eq!(reparsed.digests.sha512().len(), 128);
    assert_eq!(
        reparsed.signature_suite.as_str(),
        "openpgp_rsa_v4_historical"
    );
    assert_eq!(
        reparsed.authority_profile.as_str(),
        "historical_classical_retained_v1"
    );

    let verified = verify_retained_source_provenance(
        &reparsed,
        ProvenanceVerificationInput::OpenPgpDetached {
            source_bytes: OPENPGP_PAYLOAD,
            trust_root_armor: OPENPGP_KEY,
            signature_armor: OPENPGP_SIGNATURE,
            expected_key_armor_header: None,
            expected_issuer_fingerprint_count: Some(1),
        },
    )
    .expect("historical OpenPGP record verifies offline");
    assert_eq!(verified.record(), &reparsed);
    assert!(!verified.policy_decision().post_quantum_compliant);
    assert!(!verified.policy_decision().fips_validation_claimed);
    assert_eq!(
        verified.policy_decision().compliance_standing,
        ProvenancePolicyStanding::HistoricalClassicalAcceptedNotPq
    );
    assert_eq!(
        verified.policy_decision().renewal_required_before,
        Some("2030-12-31")
    );
    assert_eq!(
        verified.record_digest(),
        &reparsed.canonical_digest().expect("digest")
    );
    assert_eq!(
        verified
            .record()
            .evaluate_policy(VerificationAuthorityProfile::ProspectiveCnsa20PqV1),
        Err(RetainedSourceProvenanceError::AlgorithmDowngrade)
    );
}

#[test]
fn historical_alpine_apk_rsa_sha1_verifies_offline_and_stays_distinct_from_pq() {
    let fixture = alpine_fixture();
    let record = historical_alpine_record(&fixture);
    let encoded = record.to_canonical_json().expect("canonical apk record");
    let reparsed = RetainedSourceProvenanceRecord::parse_canonical(&encoded).expect("reparsed");
    assert_eq!(
        reparsed.signature_suite.as_str(),
        "rsa_pkcs1_sha1_alpine_historical"
    );

    for key_material in [
        AlpinePublicKeyMaterial::MinirootfsTarGz(&fixture.minirootfs),
        AlpinePublicKeyMaterial::PublicKeyPem(&fixture.public_key_pem),
    ] {
        let verified = verify_retained_source_provenance(
            &reparsed,
            ProvenanceVerificationInput::AlpineApkEmbedded {
                package_bytes: &fixture.package,
                public_key: key_material,
                signed_control_bytes: &fixture.signed_control,
                signature_bytes: &fixture.signature_bytes,
                authenticated_build_date_unix: alpine_apk::LIBGCC_BUILD_DATE,
            },
        )
        .expect("historical Alpine APK record verifies offline");
        assert!(!verified.policy_decision().post_quantum_compliant);
        assert!(!verified.policy_decision().fips_validation_claimed);
        assert_eq!(
            verified.policy_decision().compliance_standing,
            ProvenancePolicyStanding::HistoricalClassicalAcceptedNotPq
        );
        assert_eq!(
            verified
                .record()
                .evaluate_policy(VerificationAuthorityProfile::ProspectiveCnsa20PqV1),
            Err(RetainedSourceProvenanceError::AlgorithmDowngrade)
        );
    }
}

#[test]
fn production_historical_provenance_preserves_all_four_editions_without_pq_relabeling() {
    let spki = "a".repeat(64);
    let records = build_production_historical_provenance(ProductionHistoricalInputs {
        rust_channel: b"rust-channel-bytes",
        alpine_minirootfs: b"alpine-minirootfs-bytes",
        alpine_libgcc: b"alpine-libgcc-bytes",
        alpine_libgcc_spki_sha256: spki.clone(),
        alpine_busybox: b"alpine-busybox-bytes",
        alpine_busybox_spki_sha256: spki,
    })
    .expect("four production historical provenance records");
    assert_eq!(records.len(), 4);
    assert_eq!(records[0].source_edition.edition, "1.97.1");
    assert_eq!(records[0].date_evidence.iso8601_date, "2026-07-16");
    assert_eq!(records[1].source_edition.edition, "3.23.3");
    assert_eq!(records[1].date_evidence.iso8601_date, "2026-01-27");
    assert_eq!(records[2].source_edition.edition, "15.2.0-r2");
    assert_eq!(records[2].date_evidence.iso8601_date, "2025-10-30");
    assert_eq!(records[3].source_edition.edition, "1.37.0-r30");
    assert_eq!(records[3].date_evidence.iso8601_date, "2025-12-16");
    for record in &records {
        assert_eq!(
            record.authority_profile,
            VerificationAuthorityProfile::HistoricalClassicalRetainedV1
        );
        assert_eq!(
            record.compliance_standing,
            ProvenancePolicyStanding::HistoricalClassicalAcceptedNotPq
        );
        let canonical = record.to_canonical_json().expect("canonical");
        assert_eq!(
            RetainedSourceProvenanceRecord::parse_canonical(&canonical).expect("round-trip"),
            *record
        );
        assert_eq!(
            record.evaluate_policy(VerificationAuthorityProfile::ProspectiveCnsa20PqV1),
            Err(RetainedSourceProvenanceError::AlgorithmDowngrade)
        );
    }
}

fn decode_gzip(bytes: &[u8]) -> (usize, Vec<u8>) {
    let mut decoder = GzDecoder::new(Cursor::new(bytes));
    let mut out = Vec::new();
    decoder.read_to_end(&mut out).expect("gzip member");
    let consumed = usize::try_from(decoder.into_inner().position()).expect("gzip position");
    (consumed, out)
}

fn extract_first_tar_entry(tar_bytes: &[u8]) -> Vec<u8> {
    let mut archive = tar::Archive::new(Cursor::new(tar_bytes));
    let mut entry = archive
        .entries()
        .expect("tar entries")
        .next()
        .expect("first tar entry")
        .expect("valid tar entry");
    let mut bytes = Vec::new();
    entry.read_to_end(&mut bytes).expect("tar entry bytes");
    bytes
}

fn decode_fixture_base64(text: &str) -> Vec<u8> {
    let encoded = text
        .bytes()
        .filter(|byte| !byte.is_ascii_whitespace())
        .collect::<Vec<_>>();
    let mut result = Vec::with_capacity(encoded.len() / 4 * 3);
    for chunk in encoded.as_chunks::<4>().0 {
        let value = |byte| match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => 0,
            _ => panic!("fixture base64 is checked in and canonical"),
        };
        let values = [
            value(chunk[0]),
            value(chunk[1]),
            value(chunk[2]),
            value(chunk[3]),
        ];
        result.push((values[0] << 2) | (values[1] >> 4));
        if chunk[2] != b'=' {
            result.push((values[1] << 4) | (values[2] >> 2));
        }
        if chunk[3] != b'=' {
            result.push((values[2] << 6) | values[3]);
        }
    }
    result
}
