//! Native pure-Rust FIPS 204 ML-DSA-87 signature verification and RFC 10073
//! section 9.3 key-separation checks for retained runtime-source provenance.

use fips204::ml_dsa_87::{self, PK_LEN, SIG_LEN};
use fips204::traits::{SerDes as _, Verifier as _};

use super::{
    ML_DSA_87_PUBLIC_KEY_BYTES, ML_DSA_87_SIGNATURE_BYTES, RetainedSourceProvenanceError,
    RetainedSourceProvenanceRecord, SignatureSuite, sha384_hex,
};

/// Exact byte length of the FIPS 204 public seed (`rho`) prefix in an ML-DSA-87
/// public key and the minimum shared key-prefix window checked under RFC 10073
/// section 9.3 key separation.
pub const ML_DSA_87_RHO_PREFIX_BYTES: usize = 32;

/// Fixed FIPS 204 context string (`|ctx| <= 255`) domain-separating prospective
/// retained-source ML-DSA-87 signatures from all other signing domains.
pub const ML_DSA_87_SIGNING_CONTEXT: &[u8] = b"retonr-retained-source-provenance-ml-dsa-87-v1";

const _: () = {
    assert!(PK_LEN == ML_DSA_87_PUBLIC_KEY_BYTES);
    assert!(SIG_LEN == ML_DSA_87_SIGNATURE_BYTES);
    assert!(ML_DSA_87_SIGNING_CONTEXT.len() <= 255);
};

/// One key-usage entry checked under RFC 10073 section 9.3 key-separation rules.
///
/// Key IDs, fingerprints, raw key material, and 32-byte key / `rho` prefixes
/// must never be reused across classical and post-quantum suites or across
/// distinct signing roles.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct KeySeparationEntry<'a> {
    /// Non-empty logical signing role (for example `"rust_channel_manifest"`).
    pub role: &'a str,
    /// Cryptographic signature suite bound to this key.
    pub suite: SignatureSuite,
    /// Optional explicit key identifier (for example `OpenPGP` 16-hex key ID).
    pub key_id: Option<&'a str>,
    /// Verified key fingerprint bound to this entry.
    pub fingerprint: &'a str,
    /// Optional raw public key bytes (for ML-DSA-87, the first 32 bytes are `rho`).
    pub raw_public_key_bytes: Option<&'a [u8]>,
}

/// Returns the canonical, domain-bound payload signed and verified by
/// prospective FIPS 204 ML-DSA-87 provenance records.
///
/// Because `RetainedSourceProvenanceRecord` binds immutable source byte size,
/// `sha256`/`sha384`/`sha512` digests, edition metadata, trust-root identity,
/// timestamp evidence, signature suite, and authority profile in canonical
/// compact JSON, any single-bit tamper to source bytes or metadata invalidates
/// the ML-DSA-87 signature.
///
/// # Errors
///
/// Returns [`RetainedSourceProvenanceError::AlgorithmDowngrade`] if `record` is
/// not a prospective ML-DSA-87 record, or another
/// [`RetainedSourceProvenanceError`] if record validation fails.
pub fn prospective_ml_dsa_87_signing_payload(
    record: &RetainedSourceProvenanceRecord,
) -> Result<Vec<u8>, RetainedSourceProvenanceError> {
    if record.signature_suite != SignatureSuite::MlDsa87Fips204Prospective {
        return Err(RetainedSourceProvenanceError::AlgorithmDowngrade);
    }
    record.to_canonical_json()
}

/// Verifies a prospective FIPS 204 ML-DSA-87 signature over `record` using pure
/// Rust (`fips204`) with zero network access and zero FFI.
pub(super) fn verify_native_ml_dsa_87_signature(
    record: &RetainedSourceProvenanceRecord,
    public_key_bytes: &[u8],
    signature_bytes: &[u8],
) -> Result<(), RetainedSourceProvenanceError> {
    let pk_array: [u8; PK_LEN] = public_key_bytes
        .try_into()
        .map_err(|_| RetainedSourceProvenanceError::MalformedPqEnvelope)?;
    let sig_array: [u8; SIG_LEN] = signature_bytes
        .try_into()
        .map_err(|_| RetainedSourceProvenanceError::MalformedPqEnvelope)?;

    if pk_array[..ML_DSA_87_RHO_PREFIX_BYTES]
        .iter()
        .all(|&byte| byte == 0)
    {
        return Err(RetainedSourceProvenanceError::MalformedPqEnvelope);
    }

    if sha384_hex(public_key_bytes) != record.key_identity.fingerprint {
        return Err(RetainedSourceProvenanceError::TrustRootMismatch);
    }

    let public_key = ml_dsa_87::PublicKey::try_from_bytes(pk_array)
        .map_err(|_| RetainedSourceProvenanceError::MalformedPqEnvelope)?;
    let payload = prospective_ml_dsa_87_signing_payload(record)?;

    if !public_key.verify(&payload, &sig_array, ML_DSA_87_SIGNING_CONTEXT) {
        return Err(RetainedSourceProvenanceError::SignatureVerificationFailed);
    }
    Ok(())
}

/// Enforces RFC 10073 section 9.3 key-separation rules across a set of key
/// entries.
///
/// Rejects any empty role/fingerprint or any reuse of key IDs, fingerprints,
/// raw key material, or shared 32-byte key / `rho` prefixes across classical
/// and post-quantum suites or across distinct roles (as well as distinct
/// ML-DSA-87 keys sharing the same 32-byte `rho` prefix).
///
/// # Errors
///
/// Returns [`RetainedSourceProvenanceError::KeySeparationViolation`] whenever
/// any entry is malformed or violates RFC 10073 section 9.3 key separation.
pub fn verify_rfc10073_key_separation(
    entries: &[KeySeparationEntry<'_>],
) -> Result<(), RetainedSourceProvenanceError> {
    for entry in entries {
        validate_entry_fields(entry)?;
    }
    for (idx, left) in entries.iter().enumerate() {
        for right in &entries[idx + 1..] {
            check_entry_pair(left, right)?;
        }
    }
    Ok(())
}

/// Enforces RFC 10073 section 9.3 key-separation rules across a bundle of
/// retained-source provenance records.
///
/// Rejects any record bundle that reuses a key ID or fingerprint across
/// different signature suites (including classical vs post-quantum) or across
/// distinct trust-root roles.
///
/// # Errors
///
/// Returns [`RetainedSourceProvenanceError::KeySeparationViolation`] if any
/// record pair violates key separation, or another
/// [`RetainedSourceProvenanceError`] if any record fails structural validation.
pub fn verify_provenance_bundle_key_separation(
    records: &[RetainedSourceProvenanceRecord],
) -> Result<(), RetainedSourceProvenanceError> {
    for record in records {
        record.validate_structure()?;
    }
    let entries: Vec<KeySeparationEntry<'_>> = records
        .iter()
        .map(|record| KeySeparationEntry {
            role: record.key_identity.trust_root_path.as_str(),
            suite: record.signature_suite,
            key_id: record.key_identity.key_id.as_deref(),
            fingerprint: record.key_identity.fingerprint.as_str(),
            raw_public_key_bytes: None,
        })
        .collect();
    verify_rfc10073_key_separation(&entries)
}

fn validate_entry_fields(
    entry: &KeySeparationEntry<'_>,
) -> Result<(), RetainedSourceProvenanceError> {
    if entry.role.trim().is_empty() || entry.fingerprint.trim().is_empty() {
        return Err(RetainedSourceProvenanceError::KeySeparationViolation);
    }
    if let Some(key_id) = entry.key_id
        && key_id.trim().is_empty()
    {
        return Err(RetainedSourceProvenanceError::KeySeparationViolation);
    }
    if let Some(raw) = entry.raw_public_key_bytes
        && raw.is_empty()
    {
        return Err(RetainedSourceProvenanceError::KeySeparationViolation);
    }
    Ok(())
}

fn check_entry_pair(
    left: &KeySeparationEntry<'_>,
    right: &KeySeparationEntry<'_>,
) -> Result<(), RetainedSourceProvenanceError> {
    let cross_suite = left.suite != right.suite;
    let cross_role = left.role != right.role;
    let crosses_boundary = cross_suite || cross_role;

    if crosses_boundary {
        if left.fingerprint.eq_ignore_ascii_case(right.fingerprint) {
            return Err(RetainedSourceProvenanceError::KeySeparationViolation);
        }
        if let (Some(left_id), Some(right_id)) = (left.key_id, right.key_id)
            && left_id.eq_ignore_ascii_case(right_id)
        {
            return Err(RetainedSourceProvenanceError::KeySeparationViolation);
        }
    }

    if let (Some(left_raw), Some(right_raw)) =
        (left.raw_public_key_bytes, right.raw_public_key_bytes)
    {
        if crosses_boundary && left_raw == right_raw {
            return Err(RetainedSourceProvenanceError::KeySeparationViolation);
        }
        if left_raw.len() >= ML_DSA_87_RHO_PREFIX_BYTES
            && right_raw.len() >= ML_DSA_87_RHO_PREFIX_BYTES
            && left_raw[..ML_DSA_87_RHO_PREFIX_BYTES] == right_raw[..ML_DSA_87_RHO_PREFIX_BYTES]
            && (crosses_boundary || left_raw != right_raw)
        {
            return Err(RetainedSourceProvenanceError::KeySeparationViolation);
        }
    }

    Ok(())
}
