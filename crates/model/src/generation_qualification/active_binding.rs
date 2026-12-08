//! Inert record of the single active generation qualification binding.
//!
//! The binding selects one exact `Qualified` qualification record through its
//! `Activate` decision without granting launch, runtime, or live-use authority.

use std::fmt;

use rewrite_types::Digest;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::codec::{append_digest, append_u32};
use super::{
    GENERATION_QUALIFICATION_SCHEMA_VERSION, GenerationActivationActionV1,
    GenerationActivationDecisionId, GenerationActivationDecisionV1, GenerationQualificationId,
    GenerationQualificationRecordV1, GenerationQualificationStatusV1, GenerationSystemId,
};

/// Identity domain for one active generation binding.
pub const ACTIVE_GENERATION_BINDING_ID_DOMAIN: &[u8] = b"retonr:active-generation-binding:v1\0";
/// Maximum JSON bytes accepted for one active generation binding.
pub const MAX_ACTIVE_GENERATION_BINDING_JSON_BYTES: usize = 16_384;
/// Maximum canonical identity bytes for one active generation binding.
pub const MAX_ACTIVE_GENERATION_BINDING_CANONICAL_BYTES: usize = 4_096;

/// Content-derived identity of one active generation binding.
#[derive(Clone, Debug, Deserialize, Eq, Hash, JsonSchema, PartialEq, Serialize)]
#[serde(transparent)]
pub struct ActiveGenerationBindingId(Digest);

impl ActiveGenerationBindingId {
    /// Returns the digest that defines this inert portable identity.
    #[must_use]
    pub const fn digest(&self) -> &Digest {
        &self.0
    }

    fn from_canonical_bytes(bytes: &[u8]) -> Self {
        Self(Digest::sha256(bytes))
    }
}

/// Independently validated parent records for one active generation binding.
#[derive(Clone, Copy)]
pub struct ActiveGenerationBindingV1Relations<'a> {
    /// Exact `Activate` decision authorizing this binding.
    pub activation_decision: &'a GenerationActivationDecisionV1,
    /// Exact `Qualified` qualification record named by that decision.
    pub qualification_record: &'a GenerationQualificationRecordV1,
}

/// Inert pointer to the currently active `Qualified` generation tuple.
///
/// The binding selects one exact verified qualification identity without
/// granting launch, runtime, request, or live-use authority.
#[derive(Clone, Eq, JsonSchema, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ActiveGenerationBindingV1 {
    schema_version: u32,
    generation_activation_decision_id: GenerationActivationDecisionId,
    generation_qualification_id: GenerationQualificationId,
    target_generation_system_id: GenerationSystemId,
    #[serde(skip)]
    id: ActiveGenerationBindingId,
}

impl ActiveGenerationBindingV1 {
    /// Derives one active generation binding from an `Activate` decision and
    /// matching `Qualified` qualification record.
    ///
    /// This constructor produces inert data only and grants no launch or
    /// live-use authority.
    ///
    /// # Errors
    ///
    /// Returns a content-free error when the decision is not `Activate`, the
    /// qualification record is not `Qualified`, the parent identities disagree,
    /// or canonical identity bytes exceed their ceiling.
    pub fn new(
        relations: &ActiveGenerationBindingV1Relations<'_>,
    ) -> Result<Self, ActiveGenerationBindingV1Error> {
        Self::build(*relations, None)
    }

    /// Decodes bounded canonical JSON against independently held parent records.
    ///
    /// # Errors
    ///
    /// Returns a content-free error for oversized, malformed, noncanonical,
    /// unsupported, non-qualified, wrong-action, or substituted input.
    pub fn from_json_bytes(
        bytes: &[u8],
        relations: &ActiveGenerationBindingV1Relations<'_>,
    ) -> Result<Self, ActiveGenerationBindingV1Error> {
        if bytes.len() > MAX_ACTIVE_GENERATION_BINDING_JSON_BYTES {
            return Err(ActiveGenerationBindingV1Error::EncodedRecordTooLarge);
        }
        let wire: BindingWire = serde_json::from_slice(bytes)
            .map_err(|_| ActiveGenerationBindingV1Error::InvalidEncoding)?;
        if wire.schema_version != GENERATION_QUALIFICATION_SCHEMA_VERSION {
            return Err(ActiveGenerationBindingV1Error::UnsupportedSchema);
        }
        let value = Self::build(*relations, Some(&wire))?;
        let canonical = serde_json::to_vec(&value)
            .map_err(|_| ActiveGenerationBindingV1Error::InvalidEncoding)?;
        if canonical != bytes {
            return Err(ActiveGenerationBindingV1Error::NonCanonicalEncoding);
        }
        Ok(value)
    }

    /// Revalidates this binding against independently held parent records.
    ///
    /// # Errors
    ///
    /// Returns a content-free error unless the supplied parents reconstruct
    /// this exact binding.
    pub fn validate_against(
        &self,
        relations: &ActiveGenerationBindingV1Relations<'_>,
    ) -> Result<(), ActiveGenerationBindingV1Error> {
        if &Self::new(relations)? == self {
            Ok(())
        } else {
            Err(ActiveGenerationBindingV1Error::RelationshipMismatch)
        }
    }

    /// Returns the portable schema version.
    #[must_use]
    pub const fn schema_version(&self) -> u32 {
        self.schema_version
    }

    /// Returns the authorizing `Activate` decision identity.
    #[must_use]
    pub const fn generation_activation_decision_id(&self) -> &GenerationActivationDecisionId {
        &self.generation_activation_decision_id
    }

    /// Returns the active qualification identity.
    #[must_use]
    pub const fn generation_qualification_id(&self) -> &GenerationQualificationId {
        &self.generation_qualification_id
    }

    /// Returns the active target generation-system identity.
    #[must_use]
    pub const fn target_generation_system_id(&self) -> &GenerationSystemId {
        &self.target_generation_system_id
    }

    /// Returns the content-derived active-binding identity.
    #[must_use]
    pub const fn active_generation_binding_id(&self) -> &ActiveGenerationBindingId {
        &self.id
    }

    fn build(
        relations: ActiveGenerationBindingV1Relations<'_>,
        wire: Option<&BindingWire>,
    ) -> Result<Self, ActiveGenerationBindingV1Error> {
        if relations.activation_decision.action() != GenerationActivationActionV1::Activate {
            return Err(ActiveGenerationBindingV1Error::InvalidActivationAction);
        }
        if relations.qualification_record.status() != GenerationQualificationStatusV1::Qualified {
            return Err(ActiveGenerationBindingV1Error::QualificationNotQualified);
        }
        let qualification_id = relations.qualification_record.generation_qualification_id();
        let target_id = relations.qualification_record.target_generation_system_id();
        if relations.activation_decision.generation_qualification_id() != Some(qualification_id)
            || relations.activation_decision.target_generation_system_id() != Some(target_id)
        {
            return Err(ActiveGenerationBindingV1Error::RelationshipMismatch);
        }
        let mut value = Self {
            schema_version: GENERATION_QUALIFICATION_SCHEMA_VERSION,
            generation_activation_decision_id: relations
                .activation_decision
                .generation_activation_decision_id()
                .clone(),
            generation_qualification_id: qualification_id.clone(),
            target_generation_system_id: target_id.clone(),
            id: ActiveGenerationBindingId::from_canonical_bytes(b"uninitialized active binding"),
        };
        if wire.is_some_and(|expected| !expected.matches(&value)) {
            return Err(ActiveGenerationBindingV1Error::RelationshipMismatch);
        }
        let canonical = value.canonical_bytes();
        if canonical.len() > MAX_ACTIVE_GENERATION_BINDING_CANONICAL_BYTES {
            return Err(ActiveGenerationBindingV1Error::CanonicalEncodingTooLarge);
        }
        value.id = ActiveGenerationBindingId::from_canonical_bytes(&canonical);
        Ok(value)
    }

    fn canonical_bytes(&self) -> Vec<u8> {
        let mut output = ACTIVE_GENERATION_BINDING_ID_DOMAIN.to_vec();
        append_u32(&mut output, self.schema_version);
        append_digest(&mut output, self.generation_activation_decision_id.digest());
        append_digest(&mut output, self.generation_qualification_id.digest());
        append_digest(&mut output, self.target_generation_system_id.digest());
        output
    }
}

impl fmt::Debug for ActiveGenerationBindingV1 {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ActiveGenerationBindingV1")
            .field("active_generation_binding_id", &self.id)
            .field(
                "generation_activation_decision_id",
                &self.generation_activation_decision_id,
            )
            .finish_non_exhaustive()
    }
}

/// Content-free failure while deriving or decoding one active generation binding.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum ActiveGenerationBindingV1Error {
    /// Encoded JSON exceeds its fixed predecode ceiling.
    #[error("active generation binding exceeds its limit")]
    EncodedRecordTooLarge,
    /// JSON is malformed, duplicated, trailing, or contains an unknown field.
    #[error("active generation binding encoding is invalid")]
    InvalidEncoding,
    /// JSON differs from the one canonical encoding.
    #[error("active generation binding encoding is noncanonical")]
    NonCanonicalEncoding,
    /// The binding schema is unsupported.
    #[error("active generation binding schema is unsupported")]
    UnsupportedSchema,
    /// Canonical identity bytes exceed their fixed ceiling.
    #[error("active generation binding identity exceeds its limit")]
    CanonicalEncodingTooLarge,
    /// Only an `Activate` decision can authorize an active binding.
    #[error("active generation binding requires an activate decision")]
    InvalidActivationAction,
    /// Only a `Qualified` qualification record can back an active binding.
    #[error("active generation binding requires a qualified record")]
    QualificationNotQualified,
    /// A parent or serialized relationship was substituted.
    #[error("active generation binding relationship does not match")]
    RelationshipMismatch,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BindingWire {
    schema_version: u32,
    generation_activation_decision_id: GenerationActivationDecisionId,
    generation_qualification_id: GenerationQualificationId,
    target_generation_system_id: GenerationSystemId,
}

impl BindingWire {
    fn matches(&self, value: &ActiveGenerationBindingV1) -> bool {
        self.schema_version == value.schema_version
            && self.generation_activation_decision_id == value.generation_activation_decision_id
            && self.generation_qualification_id == value.generation_qualification_id
            && self.target_generation_system_id == value.target_generation_system_id
    }
}
