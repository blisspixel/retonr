use serde_json::Value;

use crate::json::validate_unique_json;

use super::{
    CNSA_2_0_LEGACY_RETIREMENT_UNIX_SECONDS, FIPS_204_PUBLICATION_UNIX_SECONDS,
    KeyFingerprintScheme, MAXIMUM_PROVENANCE_RECORD_BYTES,
    RETAINED_SOURCE_PROVENANCE_SCHEMA_VERSION, RetainedSourceEdition,
    RetainedSourceProvenanceError, RetainedSourceProvenanceRecord, SignatureSuite,
    SourceDateEvidence, VerificationAuthorityProfile, VerifiedKeyIdentity, is_lowercase_hex,
    is_uppercase_hex,
};

const MAXIMUM_METADATA_FIELD_BYTES: usize = 512;

pub(super) fn parse_canonical_record(
    bytes: &[u8],
) -> Result<RetainedSourceProvenanceRecord, RetainedSourceProvenanceError> {
    if bytes.is_empty() || bytes.len() > MAXIMUM_PROVENANCE_RECORD_BYTES {
        return Err(RetainedSourceProvenanceError::RecordSizeLimit);
    }
    validate_unique_json(bytes).map_err(|()| RetainedSourceProvenanceError::MalformedRecord)?;
    let raw: Value = serde_json::from_slice(bytes)
        .map_err(|_| RetainedSourceProvenanceError::MalformedRecord)?;
    let object = raw
        .as_object()
        .ok_or(RetainedSourceProvenanceError::MalformedRecord)?;

    prevalidate_discriminants(object)?;

    let record: RetainedSourceProvenanceRecord = serde_json::from_slice(bytes)
        .map_err(|_| RetainedSourceProvenanceError::MalformedRecord)?;
    validate_record_structure(&record)?;

    let canonical = serialize_canonical_record(&record)?;
    if canonical.as_slice() != bytes {
        return Err(RetainedSourceProvenanceError::MalformedRecord);
    }
    Ok(record)
}

pub(super) fn serialize_canonical_record(
    record: &RetainedSourceProvenanceRecord,
) -> Result<Vec<u8>, RetainedSourceProvenanceError> {
    validate_record_structure(record)?;
    let encoded =
        serde_json::to_vec(record).map_err(|_| RetainedSourceProvenanceError::MalformedRecord)?;
    if encoded.is_empty() || encoded.len() > MAXIMUM_PROVENANCE_RECORD_BYTES {
        return Err(RetainedSourceProvenanceError::RecordSizeLimit);
    }
    Ok(encoded)
}

fn prevalidate_discriminants(
    object: &serde_json::Map<String, Value>,
) -> Result<(), RetainedSourceProvenanceError> {
    let schema_version = object
        .get("schema_version")
        .and_then(Value::as_u64)
        .ok_or(RetainedSourceProvenanceError::UnsupportedSchemaVersion)?;
    if schema_version != u64::from(RETAINED_SOURCE_PROVENANCE_SCHEMA_VERSION) {
        return Err(RetainedSourceProvenanceError::UnsupportedSchemaVersion);
    }

    let profile_text = object
        .get("authority_profile")
        .and_then(Value::as_str)
        .ok_or(RetainedSourceProvenanceError::UnknownAuthorityProfile)?;
    let profile = match profile_text {
        "historical_classical_retained_v1" => {
            VerificationAuthorityProfile::HistoricalClassicalRetainedV1
        }
        "prospective_cnsa_2_0_pq_v1" => VerificationAuthorityProfile::ProspectiveCnsa20PqV1,
        _ => return Err(RetainedSourceProvenanceError::UnknownAuthorityProfile),
    };
    let policy_version = object
        .get("authority_policy_version")
        .and_then(Value::as_u64)
        .ok_or(RetainedSourceProvenanceError::UnknownAuthorityProfile)?;
    if policy_version != u64::from(profile.policy_version()) {
        return Err(RetainedSourceProvenanceError::UnknownAuthorityProfile);
    }

    let suite_text = object
        .get("signature_suite")
        .and_then(Value::as_str)
        .ok_or(RetainedSourceProvenanceError::UnknownSignatureSuite)?;
    if !matches!(
        suite_text,
        "openpgp_rsa_v4_historical"
            | "rsa_pkcs1_sha1_alpine_historical"
            | "ml_dsa_87_fips204_prospective"
    ) {
        return Err(RetainedSourceProvenanceError::UnknownSignatureSuite);
    }
    Ok(())
}

pub(super) fn validate_record_structure(
    record: &RetainedSourceProvenanceRecord,
) -> Result<(), RetainedSourceProvenanceError> {
    if record.schema_version != RETAINED_SOURCE_PROVENANCE_SCHEMA_VERSION {
        return Err(RetainedSourceProvenanceError::UnsupportedSchemaVersion);
    }
    if record.authority_policy_version != record.authority_profile.policy_version() {
        return Err(RetainedSourceProvenanceError::UnknownAuthorityProfile);
    }
    if !record
        .authority_profile
        .admits_suite(record.signature_suite)
    {
        return Err(RetainedSourceProvenanceError::AlgorithmDowngrade);
    }
    if record.compliance_standing != record.authority_profile.expected_standing() {
        return Err(RetainedSourceProvenanceError::ComplianceStandingMismatch);
    }
    validate_source_edition(&record.source_edition)?;
    record.digests.validate_format()?;
    validate_key_identity(&record.key_identity, record.signature_suite)?;
    validate_date_evidence(&record.date_evidence, record.signature_suite)?;
    Ok(())
}

fn validate_source_edition(
    edition: &RetainedSourceEdition,
) -> Result<(), RetainedSourceProvenanceError> {
    if edition.byte_size == 0
        || !is_clean_text(&edition.component_name)
        || !is_clean_text(&edition.edition)
        || !is_clean_portable_path(&edition.relative_path)
        || !is_clean_text(&edition.source_locator)
    {
        return Err(RetainedSourceProvenanceError::InvalidSourceEdition);
    }
    Ok(())
}

fn validate_key_identity(
    key: &VerifiedKeyIdentity,
    suite: SignatureSuite,
) -> Result<(), RetainedSourceProvenanceError> {
    if key.scheme != suite.expected_fingerprint_scheme()
        || !is_clean_portable_path(&key.trust_root_path)
    {
        return Err(RetainedSourceProvenanceError::TrustRootMismatch);
    }
    match key.scheme {
        KeyFingerprintScheme::OpenpgpV4Sha1 => {
            if !is_uppercase_hex(&key.fingerprint, 40) {
                return Err(RetainedSourceProvenanceError::TrustRootMismatch);
            }
            let Some(key_id) = key.key_id.as_deref() else {
                return Err(RetainedSourceProvenanceError::TrustRootMismatch);
            };
            if !is_uppercase_hex(key_id, 16) || &key.fingerprint[24..] != key_id {
                return Err(RetainedSourceProvenanceError::TrustRootMismatch);
            }
        }
        KeyFingerprintScheme::SpkiDerSha256 => {
            if !is_lowercase_hex(&key.fingerprint, 64) || key.key_id.is_some() {
                return Err(RetainedSourceProvenanceError::TrustRootMismatch);
            }
        }
        KeyFingerprintScheme::MlDsa87RawSha384 => {
            if !is_lowercase_hex(&key.fingerprint, 96) || key.key_id.is_some() {
                return Err(RetainedSourceProvenanceError::TrustRootMismatch);
            }
        }
    }
    Ok(())
}

fn validate_date_evidence(
    date: &SourceDateEvidence,
    suite: SignatureSuite,
) -> Result<(), RetainedSourceProvenanceError> {
    if date.kind != suite.expected_date_evidence_kind() || date.unix_seconds == 0 {
        return Err(RetainedSourceProvenanceError::TimestampTampered);
    }
    if suite.is_historical_classical()
        && date.unix_seconds > CNSA_2_0_LEGACY_RETIREMENT_UNIX_SECONDS
    {
        return Err(RetainedSourceProvenanceError::TimestampTampered);
    }
    if suite.is_post_quantum() && date.unix_seconds < FIPS_204_PUBLICATION_UNIX_SECONDS {
        return Err(RetainedSourceProvenanceError::TimestampTampered);
    }
    let expected_date = unix_seconds_to_utc_date(date.unix_seconds)?;
    if date.iso8601_date != expected_date {
        return Err(RetainedSourceProvenanceError::TimestampTampered);
    }
    Ok(())
}

fn is_clean_text(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= MAXIMUM_METADATA_FIELD_BYTES
        && text.bytes().all(|byte| (0x20..=0x7e).contains(&byte))
}

fn is_clean_portable_path(path: &str) -> bool {
    is_clean_text(path)
        && !path.starts_with('/')
        && !path.contains('\\')
        && !path
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
}

/// Converts Unix seconds since 1970-01-01T00:00:00Z to canonical UTC `YYYY-MM-DD`.
pub(super) fn unix_seconds_to_utc_date(
    unix_seconds: u64,
) -> Result<String, RetainedSourceProvenanceError> {
    let days = i64::try_from(unix_seconds / 86_400)
        .map_err(|_| RetainedSourceProvenanceError::TimestampTampered)?;
    let shifted = days
        .checked_add(719_468)
        .ok_or(RetainedSourceProvenanceError::TimestampTampered)?;
    let era = shifted.div_euclid(146_097);
    let day_of_era = u64::try_from(shifted - era * 146_097)
        .map_err(|_| RetainedSourceProvenanceError::TimestampTampered)?;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year_of_era_i64 =
        i64::try_from(year_of_era).map_err(|_| RetainedSourceProvenanceError::TimestampTampered)?;
    let mut year = year_of_era_i64 + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let march_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * march_month + 2) / 5 + 1;
    let month = if march_month < 10 {
        march_month + 3
    } else {
        march_month - 9
    };
    if month <= 2 {
        year += 1;
    }
    if !(1970..=9999).contains(&year) {
        return Err(RetainedSourceProvenanceError::TimestampTampered);
    }
    Ok(format!("{year:04}-{month:02}-{day:02}"))
}
