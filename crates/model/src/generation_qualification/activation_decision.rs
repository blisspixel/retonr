//! Inert record of one explicit generation-activation state transition.
//!
//! A decision records either an activation of one `Qualified` qualification
//! record or a deactivation of the active generation slot. It grants no
//! launch, runtime, or live-use authority.

use std::fmt;

use rewrite_types::Digest;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::codec::{append_digest, append_u32};
use super::{
    GENERATION_QUALIFICATION_SCHEMA_VERSION, GenerationQualificationId,
    GenerationQualificationRecordV1, GenerationQualificationStatusV1, GenerationSystemId,
};

/// Identity domain for one generation-activation decision.
pub const GENERATION_ACTIVATION_DECISION_ID_DOMAIN: &[u8] =
    b"retonr:generation-activation-decision:v1\0";
/// Maximum JSON bytes accepted for one generation-activation decision.
pub const MAX_GENERATION_ACTIVATION_DECISION_JSON_BYTES: usize = 16_384;
/// Maximum canonical identity bytes for one generation-activation decision.
pub const MAX_GENERATION_ACTIVATION_DECISION_CANONICAL_BYTES: usize = 4_096;

/// Content-derived identity of one generation-activation decision.
#[derive(Clone, Debug, Deserialize, Eq, Hash, JsonSchema, PartialEq, Serialize)]
#[serde(transparent)]
pub struct GenerationActivationDecisionId(Digest);

impl GenerationActivationDecisionId {
    /// Returns the digest that defines this inert portable identity.
    #[must_use]
    pub const fn digest(&self) -> &Digest {
        &self.0
    }

    fn from_canonical_bytes(bytes: &[u8]) -> Self {
        Self(Digest::sha256(bytes))
    }
}

/// Closed transition kind for one generation-activation decision.
#[derive(Clone, Copy, Debug, Deserialize, Eq, JsonSchema, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GenerationActivationActionV1 {
    /// Select one `Qualified` generation record as the active binding.
    Activate,
    /// Clear the active generation binding slot.
    Deactivate,
}

impl GenerationActivationActionV1 {
    /// Returns the stable machine label for this transition action.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Activate => "activate",
            Self::Deactivate => "deactivate",
        }
    }

    const fn tag(self) -> u8 {
        match self {
            Self::Activate => 1,
            Self::Deactivate => 2,
        }
    }
}

/// Independently validated parent context for one generation-activation decision.
#[derive(Clone, Copy)]
pub enum GenerationActivationDecisionV1Relations<'a> {
    /// Activate one already validated `Qualified` qualification record.
    Activate {
        /// Compact qualification record whose status must be `Qualified`.
        qualification_record: &'a GenerationQualificationRecordV1,
        /// Caller-supplied idempotency digest distinguishing independent transitions.
        request_digest: &'a Digest,
    },
    /// Clear the active generation binding slot.
    Deactivate {
        /// Caller-supplied idempotency digest distinguishing independent transitions.
        request_digest: &'a Digest,
    },
}

/// Inert immutable record of one generation-activation decision.
///
/// The record names the action, idempotency digest, and for activations the
/// exact `Qualified` qualification and target generation system. It grants no
/// launch, runtime, or live-use authority.
#[derive(Clone, Eq, JsonSchema, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GenerationActivationDecisionV1 {
    schema_version: u32,
    action: GenerationActivationActionV1,
    request_digest: Digest,
    generation_qualification_id: Option<GenerationQualificationId>,
    target_generation_system_id: Option<GenerationSystemId>,
    #[serde(skip)]
    id: GenerationActivationDecisionId,
}

impl GenerationActivationDecisionV1 {
    /// Derives one immutable activation decision from validated relations.
    ///
    /// An `Activate` decision requires a qualification record whose status is
    /// `Qualified`. This constructor produces inert data only and grants no
    /// launch or live-use authority.
    ///
    /// # Errors
    ///
    /// Returns a content-free error when an `Activate` parent is not
    /// `Qualified` or when canonical identity bytes exceed their ceiling.
    pub fn new(
        relations: &GenerationActivationDecisionV1Relations<'_>,
    ) -> Result<Self, GenerationActivationDecisionV1Error> {
        Self::build(*relations, None)
    }

    /// Decodes bounded canonical JSON against independently held relations.
    ///
    /// # Errors
    ///
    /// Returns a content-free error for oversized, malformed, noncanonical,
    /// unsupported, non-qualified, or substituted input.
    pub fn from_json_bytes(
        bytes: &[u8],
        relations: &GenerationActivationDecisionV1Relations<'_>,
    ) -> Result<Self, GenerationActivationDecisionV1Error> {
        if bytes.len() > MAX_GENERATION_ACTIVATION_DECISION_JSON_BYTES {
            return Err(GenerationActivationDecisionV1Error::EncodedRecordTooLarge);
        }
        let wire: DecisionWire = serde_json::from_slice(bytes)
            .map_err(|_| GenerationActivationDecisionV1Error::InvalidEncoding)?;
        if wire.schema_version != GENERATION_QUALIFICATION_SCHEMA_VERSION {
            return Err(GenerationActivationDecisionV1Error::UnsupportedSchema);
        }
        let value = Self::build(*relations, Some(&wire))?;
        let canonical = serde_json::to_vec(&value)
            .map_err(|_| GenerationActivationDecisionV1Error::InvalidEncoding)?;
        if canonical != bytes {
            return Err(GenerationActivationDecisionV1Error::NonCanonicalEncoding);
        }
        Ok(value)
    }

    /// Revalidates this decision against independently held relations.
    ///
    /// # Errors
    ///
    /// Returns a content-free error unless the supplied relations reconstruct
    /// this exact decision.
    pub fn validate_against(
        &self,
        relations: &GenerationActivationDecisionV1Relations<'_>,
    ) -> Result<(), GenerationActivationDecisionV1Error> {
        if &Self::new(relations)? == self {
            Ok(())
        } else {
            Err(GenerationActivationDecisionV1Error::RelationshipMismatch)
        }
    }

    /// Returns the portable schema version.
    #[must_use]
    pub const fn schema_version(&self) -> u32 {
        self.schema_version
    }

    /// Returns the closed transition action.
    #[must_use]
    pub const fn action(&self) -> GenerationActivationActionV1 {
        self.action
    }

    /// Returns the caller-supplied idempotency digest.
    #[must_use]
    pub const fn request_digest(&self) -> &Digest {
        &self.request_digest
    }

    /// Returns the selected qualification identity for an `Activate` decision.
    #[must_use]
    pub const fn generation_qualification_id(&self) -> Option<&GenerationQualificationId> {
        self.generation_qualification_id.as_ref()
    }

    /// Returns the target generation-system identity for an `Activate` decision.
    #[must_use]
    pub const fn target_generation_system_id(&self) -> Option<&GenerationSystemId> {
        self.target_generation_system_id.as_ref()
    }

    /// Returns the content-derived decision identity.
    #[must_use]
    pub const fn generation_activation_decision_id(&self) -> &GenerationActivationDecisionId {
        &self.id
    }

    fn build(
        relations: GenerationActivationDecisionV1Relations<'_>,
        wire: Option<&DecisionWire>,
    ) -> Result<Self, GenerationActivationDecisionV1Error> {
        let (action, request_digest, generation_qualification_id, target_generation_system_id) =
            match relations {
                GenerationActivationDecisionV1Relations::Activate {
                    qualification_record,
                    request_digest,
                } => {
                    if qualification_record.status() != GenerationQualificationStatusV1::Qualified {
                        return Err(GenerationActivationDecisionV1Error::QualificationNotQualified);
                    }
                    (
                        GenerationActivationActionV1::Activate,
                        request_digest.clone(),
                        Some(qualification_record.generation_qualification_id().clone()),
                        Some(qualification_record.target_generation_system_id().clone()),
                    )
                }
                GenerationActivationDecisionV1Relations::Deactivate { request_digest } => (
                    GenerationActivationActionV1::Deactivate,
                    request_digest.clone(),
                    None,
                    None,
                ),
            };
        let mut value = Self {
            schema_version: GENERATION_QUALIFICATION_SCHEMA_VERSION,
            action,
            request_digest,
            generation_qualification_id,
            target_generation_system_id,
            id: GenerationActivationDecisionId::from_canonical_bytes(
                b"uninitialized activation decision",
            ),
        };
        if wire.is_some_and(|expected| !expected.matches(&value)) {
            return Err(GenerationActivationDecisionV1Error::RelationshipMismatch);
        }
        let canonical = value.canonical_bytes();
        if canonical.len() > MAX_GENERATION_ACTIVATION_DECISION_CANONICAL_BYTES {
            return Err(GenerationActivationDecisionV1Error::CanonicalEncodingTooLarge);
        }
        value.id = GenerationActivationDecisionId::from_canonical_bytes(&canonical);
        Ok(value)
    }

    fn canonical_bytes(&self) -> Vec<u8> {
        let mut output = GENERATION_ACTIVATION_DECISION_ID_DOMAIN.to_vec();
        append_u32(&mut output, self.schema_version);
        output.push(self.action.tag());
        append_digest(&mut output, &self.request_digest);
        if let Some(qualification_id) = &self.generation_qualification_id {
            output.push(1);
            append_digest(&mut output, qualification_id.digest());
        } else {
            output.push(0);
        }
        if let Some(target_id) = &self.target_generation_system_id {
            output.push(1);
            append_digest(&mut output, target_id.digest());
        } else {
            output.push(0);
        }
        output
    }
}

impl fmt::Debug for GenerationActivationDecisionV1 {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("GenerationActivationDecisionV1")
            .field("generation_activation_decision_id", &self.id)
            .field("action", &self.action)
            .finish_non_exhaustive()
    }
}

/// Content-free failure while deriving or decoding one activation decision.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum GenerationActivationDecisionV1Error {
    /// Encoded JSON exceeds its fixed predecode ceiling.
    #[error("generation activation decision exceeds its limit")]
    EncodedRecordTooLarge,
    /// JSON is malformed, duplicated, trailing, or contains an unknown field.
    #[error("generation activation decision encoding is invalid")]
    InvalidEncoding,
    /// JSON differs from the one canonical encoding.
    #[error("generation activation decision encoding is noncanonical")]
    NonCanonicalEncoding,
    /// The activation decision schema is unsupported.
    #[error("generation activation decision schema is unsupported")]
    UnsupportedSchema,
    /// Canonical identity bytes exceed their fixed ceiling.
    #[error("generation activation decision identity exceeds its limit")]
    CanonicalEncodingTooLarge,
    /// Only a `Qualified` qualification record may be activated.
    #[error("generation activation decision requires a qualified record")]
    QualificationNotQualified,
    /// A serialized field disagrees with the independently validated parent.
    #[error("generation activation decision relationship does not match")]
    RelationshipMismatch,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DecisionWire {
    schema_version: u32,
    action: GenerationActivationActionV1,
    request_digest: Digest,
    generation_qualification_id: Option<GenerationQualificationId>,
    target_generation_system_id: Option<GenerationSystemId>,
}

impl DecisionWire {
    fn matches(&self, value: &GenerationActivationDecisionV1) -> bool {
        self.schema_version == value.schema_version
            && self.action == value.action
            && self.request_digest == value.request_digest
            && self.generation_qualification_id == value.generation_qualification_id
            && self.target_generation_system_id == value.target_generation_system_id
    }
}
