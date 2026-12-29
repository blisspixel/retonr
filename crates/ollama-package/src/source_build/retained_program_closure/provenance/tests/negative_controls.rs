use serde_json::{Value, json};

use super::super::{
    AlpinePublicKeyMaterial, CNSA_2_0_LEGACY_RETIREMENT_UNIX_SECONDS, DateEvidenceKind,
    FIPS_204_PUBLICATION_UNIX_SECONDS, KeyFingerprintScheme, MAXIMUM_PROVENANCE_RECORD_BYTES,
    ML_DSA_87_PUBLIC_KEY_BYTES, ML_DSA_87_SIGNATURE_BYTES, ProvenancePolicyStanding,
    ProvenanceVerificationInput, RetainedSourceDigests, RetainedSourceProvenanceError,
    RetainedSourceProvenanceRecord, SignatureSuite, VerificationAuthorityProfile,
    verify_retained_source_provenance,
};
use super::{
    OPENPGP_CREATED, OPENPGP_KEY, OPENPGP_PAYLOAD, OPENPGP_SIGNATURE, alpine_fixture,
    historical_alpine_record, historical_openpgp_record, prospective_ml_dsa_87_record,
};
use crate::source_build::retained_program_closure::alpine_apk;

#[test]
fn rejects_wrong_source_bytes_and_each_wrong_digest_sha256_sha384_sha512() {
    let record = historical_openpgp_record();

    let mut flipped_byte = OPENPGP_PAYLOAD.to_vec();
    flipped_byte[0] ^= 1;
    let truncated = &OPENPGP_PAYLOAD[..OPENPGP_PAYLOAD.len() - 1];
    let mut extended = OPENPGP_PAYLOAD.to_vec();
    extended.push(b'!');
    for wrong_bytes in [flipped_byte.as_slice(), truncated, extended.as_slice()] {
        assert_eq!(
            verify_retained_source_provenance(
                &record,
                ProvenanceVerificationInput::OpenPgpDetached {
                    source_bytes: wrong_bytes,
                    trust_root_armor: OPENPGP_KEY,
                    signature_armor: OPENPGP_SIGNATURE,
                    expected_key_armor_header: None,
                    expected_issuer_fingerprint_count: Some(1),
                },
            ),
            Err(RetainedSourceProvenanceError::DigestMismatch)
        );
    }

    let mut recomputed_for_wrong_bytes = record.clone();
    recomputed_for_wrong_bytes.digests = RetainedSourceDigests::from_bytes(&flipped_byte);
    assert_eq!(
        verify_retained_source_provenance(
            &recomputed_for_wrong_bytes,
            ProvenanceVerificationInput::OpenPgpDetached {
                source_bytes: &flipped_byte,
                trust_root_armor: OPENPGP_KEY,
                signature_armor: OPENPGP_SIGNATURE,
                expected_key_armor_header: None,
                expected_issuer_fingerprint_count: Some(1),
            },
        ),
        Err(RetainedSourceProvenanceError::SignatureVerificationFailed)
    );

    let sha256 = record.digests.sha256().to_owned();
    let sha384 = record.digests.sha384().to_owned();
    let sha512 = record.digests.sha512().to_owned();
    let bad_digests = [
        RetainedSourceDigests::from_hex(flip_hex_char(&sha256), &sha384, &sha512).expect("hex"),
        RetainedSourceDigests::from_hex(&sha256, flip_hex_char(&sha384), &sha512).expect("hex"),
        RetainedSourceDigests::from_hex(&sha256, &sha384, flip_hex_char(&sha512)).expect("hex"),
    ];
    for digests in bad_digests {
        let mut altered = record.clone();
        altered.digests = digests;
        assert_eq!(
            verify_retained_source_provenance(
                &altered,
                ProvenanceVerificationInput::OpenPgpDetached {
                    source_bytes: OPENPGP_PAYLOAD,
                    trust_root_armor: OPENPGP_KEY,
                    signature_armor: OPENPGP_SIGNATURE,
                    expected_key_armor_header: None,
                    expected_issuer_fingerprint_count: Some(1),
                },
            ),
            Err(RetainedSourceProvenanceError::DigestMismatch)
        );
    }

    assert_eq!(
        RetainedSourceDigests::from_hex(sha256.to_uppercase(), &sha384, &sha512),
        Err(RetainedSourceProvenanceError::DigestMismatch)
    );
    assert_eq!(
        RetainedSourceDigests::from_hex(&sha256[..62], &sha384, &sha512),
        Err(RetainedSourceProvenanceError::DigestMismatch)
    );
}

#[test]
fn rejects_wrong_key_and_wrong_fingerprint_across_all_suites() {
    let mut wrong_fp = historical_openpgp_record();
    wrong_fp.key_identity.fingerprint = flip_upper_hex_char(&wrong_fp.key_identity.fingerprint);
    wrong_fp.key_identity.key_id = Some(wrong_fp.key_identity.fingerprint[24..].to_owned());
    assert_eq!(
        verify_retained_source_provenance(
            &wrong_fp,
            ProvenanceVerificationInput::OpenPgpDetached {
                source_bytes: OPENPGP_PAYLOAD,
                trust_root_armor: OPENPGP_KEY,
                signature_armor: OPENPGP_SIGNATURE,
                expected_key_armor_header: None,
                expected_issuer_fingerprint_count: Some(1),
            },
        ),
        Err(RetainedSourceProvenanceError::TrustRootMismatch)
    );

    let mut wrong_key_id = historical_openpgp_record();
    wrong_key_id.key_identity.key_id = Some("0000000000000000".to_owned());
    assert_eq!(
        wrong_key_id.validate_structure(),
        Err(RetainedSourceProvenanceError::TrustRootMismatch)
    );

    let mut missing_key_id = historical_openpgp_record();
    missing_key_id.key_identity.key_id = None;
    assert_eq!(
        missing_key_id.validate_structure(),
        Err(RetainedSourceProvenanceError::TrustRootMismatch)
    );

    let fixture = alpine_fixture();
    let mut wrong_apk_fp = historical_alpine_record(&fixture);
    wrong_apk_fp.key_identity.fingerprint = flip_hex_char(&wrong_apk_fp.key_identity.fingerprint);
    assert_eq!(
        verify_retained_source_provenance(
            &wrong_apk_fp,
            ProvenanceVerificationInput::AlpineApkEmbedded {
                package_bytes: &fixture.package,
                public_key: AlpinePublicKeyMaterial::PublicKeyPem(&fixture.public_key_pem),
                signed_control_bytes: &fixture.signed_control,
                signature_bytes: &fixture.signature_bytes,
                authenticated_build_date_unix: alpine_apk::LIBGCC_BUILD_DATE,
            },
        ),
        Err(RetainedSourceProvenanceError::TrustRootMismatch)
    );

    let mut bad_sig = fixture.signature_bytes.clone();
    bad_sig[0] ^= 1;
    assert_eq!(
        verify_retained_source_provenance(
            &historical_alpine_record(&fixture),
            ProvenanceVerificationInput::AlpineApkEmbedded {
                package_bytes: &fixture.package,
                public_key: AlpinePublicKeyMaterial::PublicKeyPem(&fixture.public_key_pem),
                signed_control_bytes: &fixture.signed_control,
                signature_bytes: &bad_sig,
                authenticated_build_date_unix: alpine_apk::LIBGCC_BUILD_DATE,
            },
        ),
        Err(RetainedSourceProvenanceError::SignatureVerificationFailed)
    );

    let pq_key = vec![0x5a_u8; ML_DSA_87_PUBLIC_KEY_BYTES];
    let mut wrong_pq_key = pq_key.clone();
    wrong_pq_key[0] ^= 1;
    let pq_sig = vec![0x3c_u8; ML_DSA_87_SIGNATURE_BYTES];
    let pq_record = prospective_ml_dsa_87_record(OPENPGP_PAYLOAD, &pq_key);
    assert_eq!(
        verify_retained_source_provenance(
            &pq_record,
            ProvenanceVerificationInput::ProspectiveMlDsa87 {
                source_bytes: OPENPGP_PAYLOAD,
                public_key_bytes: &wrong_pq_key,
                signature_bytes: &pq_sig,
                expected_timestamp_unix: Some(pq_record.date_evidence.unix_seconds),
            },
        ),
        Err(RetainedSourceProvenanceError::TrustRootMismatch)
    );
}

#[test]
fn rejects_malformed_ml_dsa_87_envelope_lengths_and_fails_closed_without_verifier() {
    let valid_key = vec![0x42_u8; ML_DSA_87_PUBLIC_KEY_BYTES];
    let valid_sig = vec![0x99_u8; ML_DSA_87_SIGNATURE_BYTES];
    let record = prospective_ml_dsa_87_record(OPENPGP_PAYLOAD, &valid_key);

    for bad_key_len in [
        0,
        32,
        ML_DSA_87_PUBLIC_KEY_BYTES - 1,
        ML_DSA_87_PUBLIC_KEY_BYTES + 1,
    ] {
        let bad_key = vec![0x42_u8; bad_key_len];
        assert_eq!(
            verify_retained_source_provenance(
                &record,
                ProvenanceVerificationInput::ProspectiveMlDsa87 {
                    source_bytes: OPENPGP_PAYLOAD,
                    public_key_bytes: &bad_key,
                    signature_bytes: &valid_sig,
                    expected_timestamp_unix: Some(record.date_evidence.unix_seconds),
                },
            ),
            Err(RetainedSourceProvenanceError::MalformedPqEnvelope)
        );
    }

    for bad_sig_len in [
        0,
        64,
        ML_DSA_87_SIGNATURE_BYTES - 1,
        ML_DSA_87_SIGNATURE_BYTES + 1,
    ] {
        let bad_sig = vec![0x99_u8; bad_sig_len];
        assert_eq!(
            verify_retained_source_provenance(
                &record,
                ProvenanceVerificationInput::ProspectiveMlDsa87 {
                    source_bytes: OPENPGP_PAYLOAD,
                    public_key_bytes: &valid_key,
                    signature_bytes: &bad_sig,
                    expected_timestamp_unix: Some(record.date_evidence.unix_seconds),
                },
            ),
            Err(RetainedSourceProvenanceError::MalformedPqEnvelope)
        );
    }

    let decision = record
        .evaluate_policy(VerificationAuthorityProfile::ProspectiveCnsa20PqV1)
        .expect("prospective PQ record matches prospective PQ policy");
    assert!(decision.post_quantum_compliant);
    assert_eq!(decision.renewal_required_before, None);

    assert_eq!(
        verify_retained_source_provenance(
            &record,
            ProvenanceVerificationInput::ProspectiveMlDsa87 {
                source_bytes: OPENPGP_PAYLOAD,
                public_key_bytes: &valid_key,
                signature_bytes: &valid_sig,
                expected_timestamp_unix: Some(record.date_evidence.unix_seconds),
            },
        ),
        Err(RetainedSourceProvenanceError::ProspectivePqVerifierUnavailable)
    );
}

#[test]
fn rejects_algorithm_downgrade_and_pq_relabeling() {
    let mut downgrade_openpgp = historical_openpgp_record();
    downgrade_openpgp.authority_profile = VerificationAuthorityProfile::ProspectiveCnsa20PqV1;
    downgrade_openpgp.compliance_standing = ProvenancePolicyStanding::ProspectivePqCompliant;
    assert_eq!(
        downgrade_openpgp.validate_structure(),
        Err(RetainedSourceProvenanceError::AlgorithmDowngrade)
    );
    let downgrade_json = serde_json::to_vec(&downgrade_openpgp).expect("downgrade json");
    assert_eq!(
        RetainedSourceProvenanceRecord::parse_canonical(&downgrade_json),
        Err(RetainedSourceProvenanceError::AlgorithmDowngrade)
    );

    let fixture = alpine_fixture();
    let mut downgrade_alpine = historical_alpine_record(&fixture);
    downgrade_alpine.authority_profile = VerificationAuthorityProfile::ProspectiveCnsa20PqV1;
    downgrade_alpine.compliance_standing = ProvenancePolicyStanding::ProspectivePqCompliant;
    assert_eq!(
        downgrade_alpine.validate_structure(),
        Err(RetainedSourceProvenanceError::AlgorithmDowngrade)
    );

    let mut relabeled_standing = historical_openpgp_record();
    relabeled_standing.compliance_standing = ProvenancePolicyStanding::ProspectivePqCompliant;
    assert_eq!(
        relabeled_standing.validate_structure(),
        Err(RetainedSourceProvenanceError::ComplianceStandingMismatch)
    );

    let pq_key = vec![0x11_u8; ML_DSA_87_PUBLIC_KEY_BYTES];
    let mut pq_under_historical = prospective_ml_dsa_87_record(OPENPGP_PAYLOAD, &pq_key);
    pq_under_historical.authority_profile =
        VerificationAuthorityProfile::HistoricalClassicalRetainedV1;
    assert_eq!(
        pq_under_historical.validate_structure(),
        Err(RetainedSourceProvenanceError::AlgorithmDowngrade)
    );

    let valid_pq = prospective_ml_dsa_87_record(OPENPGP_PAYLOAD, &pq_key);
    assert_eq!(
        verify_retained_source_provenance(
            &valid_pq,
            ProvenanceVerificationInput::OpenPgpDetached {
                source_bytes: OPENPGP_PAYLOAD,
                trust_root_armor: OPENPGP_KEY,
                signature_armor: OPENPGP_SIGNATURE,
                expected_key_armor_header: None,
                expected_issuer_fingerprint_count: Some(1),
            },
        ),
        Err(RetainedSourceProvenanceError::AlgorithmDowngrade)
    );
}

#[test]
fn rejects_missing_or_unknown_suite_profile_schema_and_noncanonical_json() {
    let base: Value = serde_json::to_value(historical_openpgp_record()).expect("json value");

    let mut missing_suite = base.clone();
    missing_suite
        .as_object_mut()
        .expect("obj")
        .remove("signature_suite");
    assert_eq!(
        RetainedSourceProvenanceRecord::parse_canonical(
            &serde_json::to_vec(&missing_suite).expect("bytes")
        ),
        Err(RetainedSourceProvenanceError::UnknownSignatureSuite)
    );

    let mut unknown_suite = base.clone();
    unknown_suite["signature_suite"] = json!("ed25519_unreviewed");
    assert_eq!(
        RetainedSourceProvenanceRecord::parse_canonical(
            &serde_json::to_vec(&unknown_suite).expect("bytes")
        ),
        Err(RetainedSourceProvenanceError::UnknownSignatureSuite)
    );

    let mut missing_profile = base.clone();
    missing_profile
        .as_object_mut()
        .expect("obj")
        .remove("authority_profile");
    assert_eq!(
        RetainedSourceProvenanceRecord::parse_canonical(
            &serde_json::to_vec(&missing_profile).expect("bytes")
        ),
        Err(RetainedSourceProvenanceError::UnknownAuthorityProfile)
    );

    let mut unknown_profile = base.clone();
    unknown_profile["authority_profile"] = json!("legacy_any_v0");
    assert_eq!(
        RetainedSourceProvenanceRecord::parse_canonical(
            &serde_json::to_vec(&unknown_profile).expect("bytes")
        ),
        Err(RetainedSourceProvenanceError::UnknownAuthorityProfile)
    );

    let mut bad_policy_version = base.clone();
    bad_policy_version["authority_policy_version"] = json!(2);
    assert_eq!(
        RetainedSourceProvenanceRecord::parse_canonical(
            &serde_json::to_vec(&bad_policy_version).expect("bytes")
        ),
        Err(RetainedSourceProvenanceError::UnknownAuthorityProfile)
    );

    let mut bad_schema = base.clone();
    bad_schema["schema_version"] = json!(2);
    assert_eq!(
        RetainedSourceProvenanceRecord::parse_canonical(
            &serde_json::to_vec(&bad_schema).expect("bytes")
        ),
        Err(RetainedSourceProvenanceError::UnsupportedSchemaVersion)
    );

    let canonical = historical_openpgp_record()
        .to_canonical_json()
        .expect("canonical");
    let mut with_newline = canonical.clone();
    with_newline.push(b'\n');
    assert_eq!(
        RetainedSourceProvenanceRecord::parse_canonical(&with_newline),
        Err(RetainedSourceProvenanceError::MalformedRecord)
    );

    let mut with_extra = base;
    with_extra["unexpected"] = json!(true);
    assert_eq!(
        RetainedSourceProvenanceRecord::parse_canonical(
            &serde_json::to_vec(&with_extra).expect("bytes")
        ),
        Err(RetainedSourceProvenanceError::MalformedRecord)
    );

    assert_eq!(
        RetainedSourceProvenanceRecord::parse_canonical(b""),
        Err(RetainedSourceProvenanceError::RecordSizeLimit)
    );
    assert_eq!(
        RetainedSourceProvenanceRecord::parse_canonical(&vec![
            b' ';
            MAXIMUM_PROVENANCE_RECORD_BYTES + 1
        ]),
        Err(RetainedSourceProvenanceError::RecordSizeLimit)
    );
}

#[test]
fn rejects_tampered_timestamps_and_invalid_edition_paths() {
    let mut shifted_openpgp = historical_openpgp_record();
    shifted_openpgp.date_evidence.unix_seconds = OPENPGP_CREATED + 1;
    assert_eq!(
        verify_retained_source_provenance(
            &shifted_openpgp,
            ProvenanceVerificationInput::OpenPgpDetached {
                source_bytes: OPENPGP_PAYLOAD,
                trust_root_armor: OPENPGP_KEY,
                signature_armor: OPENPGP_SIGNATURE,
                expected_key_armor_header: None,
                expected_issuer_fingerprint_count: Some(1),
            },
        ),
        Err(RetainedSourceProvenanceError::TimestampTampered)
    );

    let mut wrong_iso_date = historical_openpgp_record();
    wrong_iso_date.date_evidence.iso8601_date = "2023-11-15".to_owned();
    assert_eq!(
        wrong_iso_date.validate_structure(),
        Err(RetainedSourceProvenanceError::TimestampTampered)
    );

    let mut postdated_classical = historical_openpgp_record();
    postdated_classical.date_evidence.unix_seconds = CNSA_2_0_LEGACY_RETIREMENT_UNIX_SECONDS + 1;
    postdated_classical.date_evidence.iso8601_date = "2031-01-01".to_owned();
    assert_eq!(
        postdated_classical.validate_structure(),
        Err(RetainedSourceProvenanceError::TimestampTampered)
    );

    let mut wrong_date_kind = historical_openpgp_record();
    wrong_date_kind.date_evidence.kind = DateEvidenceKind::AlpineApkBuildDate;
    assert_eq!(
        wrong_date_kind.validate_structure(),
        Err(RetainedSourceProvenanceError::TimestampTampered)
    );

    let fixture = alpine_fixture();
    let apk_record = historical_alpine_record(&fixture);
    assert_eq!(
        verify_retained_source_provenance(
            &apk_record,
            ProvenanceVerificationInput::AlpineApkEmbedded {
                package_bytes: &fixture.package,
                public_key: AlpinePublicKeyMaterial::PublicKeyPem(&fixture.public_key_pem),
                signed_control_bytes: &fixture.signed_control,
                signature_bytes: &fixture.signature_bytes,
                authenticated_build_date_unix: alpine_apk::LIBGCC_BUILD_DATE + 1,
            },
        ),
        Err(RetainedSourceProvenanceError::TimestampTampered)
    );

    let pq_key = vec![0x77_u8; ML_DSA_87_PUBLIC_KEY_BYTES];
    let pq_sig = vec![0x88_u8; ML_DSA_87_SIGNATURE_BYTES];
    let mut pre_fips204_pq = prospective_ml_dsa_87_record(OPENPGP_PAYLOAD, &pq_key);
    pre_fips204_pq.date_evidence.unix_seconds = FIPS_204_PUBLICATION_UNIX_SECONDS - 1;
    pre_fips204_pq.date_evidence.iso8601_date = "2024-08-12".to_owned();
    assert_eq!(
        pre_fips204_pq.validate_structure(),
        Err(RetainedSourceProvenanceError::TimestampTampered)
    );

    let valid_pq = prospective_ml_dsa_87_record(OPENPGP_PAYLOAD, &pq_key);
    assert_eq!(
        verify_retained_source_provenance(
            &valid_pq,
            ProvenanceVerificationInput::ProspectiveMlDsa87 {
                source_bytes: OPENPGP_PAYLOAD,
                public_key_bytes: &pq_key,
                signature_bytes: &pq_sig,
                expected_timestamp_unix: Some(valid_pq.date_evidence.unix_seconds + 1),
            },
        ),
        Err(RetainedSourceProvenanceError::TimestampTampered)
    );

    let mut escaping_path = historical_openpgp_record();
    escaping_path.source_edition.relative_path = "../escape.txt".to_owned();
    assert_eq!(
        escaping_path.validate_structure(),
        Err(RetainedSourceProvenanceError::InvalidSourceEdition)
    );

    let mut wrong_scheme = historical_openpgp_record();
    wrong_scheme.key_identity.scheme = KeyFingerprintScheme::SpkiDerSha256;
    assert_eq!(
        wrong_scheme.validate_structure(),
        Err(RetainedSourceProvenanceError::TrustRootMismatch)
    );
    assert_eq!(
        SignatureSuite::MlDsa87Fips204Prospective.as_str(),
        "ml_dsa_87_fips204_prospective"
    );
}

fn flip_hex_char(hex: &str) -> String {
    let mut bytes = hex.as_bytes().to_vec();
    bytes[0] = if bytes[0] == b'0' { b'1' } else { b'0' };
    String::from_utf8(bytes).expect("valid hex")
}

fn flip_upper_hex_char(hex: &str) -> String {
    let mut bytes = hex.as_bytes().to_vec();
    bytes[0] = if bytes[0] == b'0' { b'1' } else { b'0' };
    String::from_utf8(bytes).expect("valid hex")
}
