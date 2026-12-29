use fips204::ml_dsa_87;
use fips204::traits::{KeyGen as _, SerDes as _, Signer as _};

use super::super::{
    KeySeparationEntry, ML_DSA_87_PUBLIC_KEY_BYTES, ML_DSA_87_RHO_PREFIX_BYTES,
    ML_DSA_87_SIGNATURE_BYTES, ML_DSA_87_SIGNING_CONTEXT, ProvenancePolicyStanding,
    ProvenanceVerificationInput, RetainedSourceDigests, RetainedSourceProvenanceError,
    RetainedSourceProvenanceRecord, SignatureSuite, prospective_ml_dsa_87_signing_payload,
    sha384_hex, verify_provenance_bundle_key_separation, verify_retained_source_provenance,
    verify_rfc10073_key_separation,
};
use super::{
    OPENPGP_FINGERPRINT, OPENPGP_KEY_ID, OPENPGP_PAYLOAD, historical_openpgp_record,
    prospective_ml_dsa_87_record,
};

fn sign_prospective_record(
    key_seed: [u8; 32],
    sign_seed: [u8; 32],
    source: &[u8],
) -> (
    RetainedSourceProvenanceRecord,
    [u8; ML_DSA_87_PUBLIC_KEY_BYTES],
    [u8; ML_DSA_87_SIGNATURE_BYTES],
) {
    let (public_key, private_key) = ml_dsa_87::KG::keygen_from_seed(&key_seed);
    let pk_bytes = public_key.into_bytes();
    let record = prospective_ml_dsa_87_record(source, &pk_bytes);
    let payload = prospective_ml_dsa_87_signing_payload(&record).expect("canonical payload");
    let signature = private_key
        .try_sign_with_seed(&sign_seed, &payload, ML_DSA_87_SIGNING_CONTEXT)
        .expect("deterministic FIPS 204 ML-DSA-87 signature");
    (record, pk_bytes, signature)
}

#[test]
fn native_fips204_ml_dsa_87_prospective_record_verifies_offline() {
    let source = b"prospective-cnsa-2-0-retained-runtime-source-bytes";
    let (record, pk_bytes, signature) = sign_prospective_record([0x17; 32], [0x29; 32], source);

    let encoded = record.to_canonical_json().expect("canonical pq json");
    let reparsed = RetainedSourceProvenanceRecord::parse_canonical(&encoded).expect("reparsed pq");
    assert_eq!(reparsed, record);

    let verified = verify_retained_source_provenance(
        &reparsed,
        ProvenanceVerificationInput::ProspectiveMlDsa87 {
            source_bytes: source,
            public_key_bytes: &pk_bytes,
            signature_bytes: &signature,
            expected_timestamp_unix: Some(reparsed.date_evidence.unix_seconds),
        },
    )
    .expect("real FIPS 204 ML-DSA-87 signature verifies offline");

    assert_eq!(verified.record(), &reparsed);
    assert_eq!(
        verified.record_digest(),
        &reparsed.canonical_digest().expect("digest")
    );
    assert!(verified.policy_decision().post_quantum_compliant);
    assert!(!verified.policy_decision().fips_validation_claimed);
    assert_eq!(
        verified.policy_decision().compliance_standing,
        ProvenancePolicyStanding::ProspectivePqCompliant
    );
    assert_eq!(verified.policy_decision().renewal_required_before, None);
}

#[test]
fn native_ml_dsa_87_rejects_single_bit_signature_flips_and_wrong_context() {
    let source = b"deterministic-ml-dsa-87-signature-tamper-payload";
    let (record, pk_bytes, signature) = sign_prospective_record([0x31; 32], [0x43; 32], source);

    for byte_idx in [0, 31, 64, 1_024, ML_DSA_87_SIGNATURE_BYTES - 1] {
        let mut flipped = signature;
        flipped[byte_idx] ^= 0x01;
        assert_eq!(
            verify_retained_source_provenance(
                &record,
                ProvenanceVerificationInput::ProspectiveMlDsa87 {
                    source_bytes: source,
                    public_key_bytes: &pk_bytes,
                    signature_bytes: &flipped,
                    expected_timestamp_unix: Some(record.date_evidence.unix_seconds),
                },
            ),
            Err(RetainedSourceProvenanceError::SignatureVerificationFailed)
        );
    }

    let (_, private_key) = ml_dsa_87::KG::keygen_from_seed(&[0x31; 32]);
    let payload = prospective_ml_dsa_87_signing_payload(&record).expect("payload");
    let wrong_ctx_sig = private_key
        .try_sign_with_seed(&[0x43; 32], &payload, b"wrong-signing-context")
        .expect("wrong-context signature");
    assert_eq!(
        verify_retained_source_provenance(
            &record,
            ProvenanceVerificationInput::ProspectiveMlDsa87 {
                source_bytes: source,
                public_key_bytes: &pk_bytes,
                signature_bytes: &wrong_ctx_sig,
                expected_timestamp_unix: Some(record.date_evidence.unix_seconds),
            },
        ),
        Err(RetainedSourceProvenanceError::SignatureVerificationFailed)
    );
}

#[test]
fn native_ml_dsa_87_rejects_payload_metadata_tamper_wrong_key_and_zero_rho() {
    let source = b"immutable-payload-for-ml-dsa-87-tamper-checks";
    let (record, pk_bytes, signature) = sign_prospective_record([0x51; 32], [0x61; 32], source);

    let mut tampered_source = source.to_vec();
    tampered_source[0] ^= 0x01;
    assert_eq!(
        verify_retained_source_provenance(
            &record,
            ProvenanceVerificationInput::ProspectiveMlDsa87 {
                source_bytes: &tampered_source,
                public_key_bytes: &pk_bytes,
                signature_bytes: &signature,
                expected_timestamp_unix: Some(record.date_evidence.unix_seconds),
            },
        ),
        Err(RetainedSourceProvenanceError::DigestMismatch)
    );

    let mut recomputed_digests = record.clone();
    recomputed_digests.digests = RetainedSourceDigests::from_bytes(&tampered_source);
    assert_eq!(
        verify_retained_source_provenance(
            &recomputed_digests,
            ProvenanceVerificationInput::ProspectiveMlDsa87 {
                source_bytes: &tampered_source,
                public_key_bytes: &pk_bytes,
                signature_bytes: &signature,
                expected_timestamp_unix: Some(recomputed_digests.date_evidence.unix_seconds),
            },
        ),
        Err(RetainedSourceProvenanceError::SignatureVerificationFailed)
    );

    let mut tampered_edition = record.clone();
    tampered_edition.source_edition.edition = "2027.2-tampered".to_owned();
    assert_eq!(
        verify_retained_source_provenance(
            &tampered_edition,
            ProvenanceVerificationInput::ProspectiveMlDsa87 {
                source_bytes: source,
                public_key_bytes: &pk_bytes,
                signature_bytes: &signature,
                expected_timestamp_unix: Some(tampered_edition.date_evidence.unix_seconds),
            },
        ),
        Err(RetainedSourceProvenanceError::SignatureVerificationFailed)
    );

    let (wrong_pk, _) = ml_dsa_87::KG::keygen_from_seed(&[0x73; 32]);
    let wrong_pk_bytes = wrong_pk.into_bytes();
    assert_eq!(
        verify_retained_source_provenance(
            &record,
            ProvenanceVerificationInput::ProspectiveMlDsa87 {
                source_bytes: source,
                public_key_bytes: &wrong_pk_bytes,
                signature_bytes: &signature,
                expected_timestamp_unix: Some(record.date_evidence.unix_seconds),
            },
        ),
        Err(RetainedSourceProvenanceError::TrustRootMismatch)
    );

    let mut swapped_key_record = record;
    swapped_key_record.key_identity.fingerprint = sha384_hex(&wrong_pk_bytes);
    assert_eq!(
        verify_retained_source_provenance(
            &swapped_key_record,
            ProvenanceVerificationInput::ProspectiveMlDsa87 {
                source_bytes: source,
                public_key_bytes: &wrong_pk_bytes,
                signature_bytes: &signature,
                expected_timestamp_unix: Some(swapped_key_record.date_evidence.unix_seconds),
            },
        ),
        Err(RetainedSourceProvenanceError::SignatureVerificationFailed)
    );

    let mut zero_rho_pk = pk_bytes;
    zero_rho_pk[..ML_DSA_87_RHO_PREFIX_BYTES].fill(0);
    let zero_rho_record = prospective_ml_dsa_87_record(source, &zero_rho_pk);
    assert_eq!(
        verify_retained_source_provenance(
            &zero_rho_record,
            ProvenanceVerificationInput::ProspectiveMlDsa87 {
                source_bytes: source,
                public_key_bytes: &zero_rho_pk,
                signature_bytes: &signature,
                expected_timestamp_unix: Some(zero_rho_record.date_evidence.unix_seconds),
            },
        ),
        Err(RetainedSourceProvenanceError::MalformedPqEnvelope)
    );

    assert_eq!(
        prospective_ml_dsa_87_signing_payload(&historical_openpgp_record()),
        Err(RetainedSourceProvenanceError::AlgorithmDowngrade)
    );
}

#[test]
fn rfc10073_key_separation_accepts_disjoint_keys_and_rejects_reuse() {
    let (first_pq_key, _) = ml_dsa_87::KG::keygen_from_seed(&[0x11; 32]);
    let (second_pq_key, _) = ml_dsa_87::KG::keygen_from_seed(&[0x22; 32]);
    let first_pq_bytes = first_pq_key.into_bytes();
    let second_pq_bytes = second_pq_key.into_bytes();
    let first_pq_fp = sha384_hex(&first_pq_bytes);
    let second_pq_fp = sha384_hex(&second_pq_bytes);
    let classical_raw = [0xab_u8; 64];

    let disjoint = [
        KeySeparationEntry {
            role: "rust_channel_manifest",
            suite: SignatureSuite::OpenpgpRsaV4Historical,
            key_id: Some(OPENPGP_KEY_ID),
            fingerprint: OPENPGP_FINGERPRINT,
            raw_public_key_bytes: Some(&classical_raw),
        },
        KeySeparationEntry {
            role: "prospective_pq_runtime_source",
            suite: SignatureSuite::MlDsa87Fips204Prospective,
            key_id: None,
            fingerprint: &first_pq_fp,
            raw_public_key_bytes: Some(&first_pq_bytes),
        },
        KeySeparationEntry {
            role: "prospective_pq_alpine_source",
            suite: SignatureSuite::MlDsa87Fips204Prospective,
            key_id: None,
            fingerprint: &second_pq_fp,
            raw_public_key_bytes: Some(&second_pq_bytes),
        },
    ];
    verify_rfc10073_key_separation(&disjoint).expect("disjoint keys pass RFC 10073 separation");

    // 1. Reused key_id across classical and PQ suites fails closed.
    let reused_key_id = [
        disjoint[0],
        KeySeparationEntry {
            key_id: Some(&OPENPGP_KEY_ID.to_ascii_lowercase()),
            ..disjoint[1]
        },
    ];
    assert_eq!(
        verify_rfc10073_key_separation(&reused_key_id),
        Err(RetainedSourceProvenanceError::KeySeparationViolation)
    );

    // 2. Reused raw key material across distinct roles fails closed.
    let reused_raw_across_roles = [
        disjoint[1],
        KeySeparationEntry {
            role: "distinct_role_reusing_same_pq_key",
            fingerprint: &second_pq_fp,
            raw_public_key_bytes: Some(&first_pq_bytes),
            ..disjoint[2]
        },
    ];
    assert_eq!(
        verify_rfc10073_key_separation(&reused_raw_across_roles),
        Err(RetainedSourceProvenanceError::KeySeparationViolation)
    );

    // 3. Shared 32-byte rho prefix between distinct ML-DSA-87 keys or classical/PQ fails closed.
    let mut shared_rho_pq = second_pq_bytes;
    shared_rho_pq[..ML_DSA_87_RHO_PREFIX_BYTES]
        .copy_from_slice(&first_pq_bytes[..ML_DSA_87_RHO_PREFIX_BYTES]);
    let shared_rho_fp = sha384_hex(&shared_rho_pq);
    let shared_rho_entries = [
        disjoint[1],
        KeySeparationEntry {
            role: "prospective_pq_runtime_source",
            suite: SignatureSuite::MlDsa87Fips204Prospective,
            key_id: None,
            fingerprint: &shared_rho_fp,
            raw_public_key_bytes: Some(&shared_rho_pq),
        },
    ];
    assert_eq!(
        verify_rfc10073_key_separation(&shared_rho_entries),
        Err(RetainedSourceProvenanceError::KeySeparationViolation)
    );

    let mut classical_sharing_pq_rho = [0xcd_u8; 64];
    classical_sharing_pq_rho[..ML_DSA_87_RHO_PREFIX_BYTES]
        .copy_from_slice(&first_pq_bytes[..ML_DSA_87_RHO_PREFIX_BYTES]);
    let cross_suite_rho = [
        KeySeparationEntry {
            raw_public_key_bytes: Some(&classical_sharing_pq_rho),
            ..disjoint[0]
        },
        disjoint[1],
    ];
    assert_eq!(
        verify_rfc10073_key_separation(&cross_suite_rho),
        Err(RetainedSourceProvenanceError::KeySeparationViolation)
    );

    // 4. Bundle-level provenance record check rejects fingerprint reuse across trust roots.
    let hist = historical_openpgp_record();
    let mut colliding_role = hist.clone();
    colliding_role.key_identity.trust_root_path = "fixtures/other-role-key.asc".to_owned();
    assert_eq!(
        verify_provenance_bundle_key_separation(&[hist.clone(), colliding_role]),
        Err(RetainedSourceProvenanceError::KeySeparationViolation)
    );

    let pq_record = prospective_ml_dsa_87_record(OPENPGP_PAYLOAD, &first_pq_bytes);
    verify_provenance_bundle_key_separation(&[hist, pq_record])
        .expect("disjoint classical and PQ provenance records pass bundle separation");
}
