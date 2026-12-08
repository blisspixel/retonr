use rewrite_types::Digest;
use serde_json::Value;

use super::super::super::{
    ACTIVE_GENERATION_BINDING_ID_DOMAIN, ActiveGenerationBindingV1, ActiveGenerationBindingV1Error,
    ActiveGenerationBindingV1Relations, GENERATION_ACTIVATION_DECISION_ID_DOMAIN,
    GenerationActivationActionV1, GenerationActivationDecisionV1,
    GenerationActivationDecisionV1Error, GenerationActivationDecisionV1Relations,
    MAX_ACTIVE_GENERATION_BINDING_CANONICAL_BYTES, MAX_ACTIVE_GENERATION_BINDING_JSON_BYTES,
    MAX_GENERATION_ACTIVATION_DECISION_CANONICAL_BYTES,
    MAX_GENERATION_ACTIVATION_DECISION_JSON_BYTES,
};
use super::super::{
    GenerationQualificationId, GenerationQualificationRecordV1, GenerationQualificationStatusV1,
};
use super::RejectedFixture;

fn qualified_record() -> (
    GenerationQualificationRecordV1,
    GenerationQualificationRecordV1,
) {
    let fixture = RejectedFixture::new();
    let rejected =
        GenerationQualificationRecordV1::new(&fixture.relations()).expect("rejected record");
    let mut qualified = rejected.clone();
    qualified.status = GenerationQualificationStatusV1::Qualified;
    qualified.id = GenerationQualificationId::from_canonical_bytes(&qualified.canonical_bytes());
    (rejected, qualified)
}

#[test]
fn activate_decision_requires_qualified_record_and_derives_exact_identity() {
    let (rejected, qualified) = qualified_record();
    let request = super::digest("activate-request-1");

    assert_eq!(
        GenerationActivationDecisionV1::new(&GenerationActivationDecisionV1Relations::Activate {
            qualification_record: &rejected,
            request_digest: &request,
        }),
        Err(GenerationActivationDecisionV1Error::QualificationNotQualified)
    );

    let relations = GenerationActivationDecisionV1Relations::Activate {
        qualification_record: &qualified,
        request_digest: &request,
    };
    let decision = GenerationActivationDecisionV1::new(&relations).expect("activate decision");
    assert_eq!(decision.schema_version(), 1);
    assert_eq!(decision.action(), GenerationActivationActionV1::Activate);
    assert_eq!(decision.action().as_str(), "activate");
    assert_eq!(decision.request_digest(), &request);
    assert_eq!(
        decision.generation_qualification_id(),
        Some(qualified.generation_qualification_id())
    );
    assert_eq!(
        decision.target_generation_system_id(),
        Some(qualified.target_generation_system_id())
    );
    assert_decision_preimage(&decision);
    decision.validate_against(&relations).expect("revalidate");

    let other_request = super::digest("activate-request-2");
    let other_relations = GenerationActivationDecisionV1Relations::Activate {
        qualification_record: &qualified,
        request_digest: &other_request,
    };
    let other = GenerationActivationDecisionV1::new(&other_relations).expect("second decision");
    assert_ne!(
        decision.generation_activation_decision_id(),
        other.generation_activation_decision_id()
    );
    assert_eq!(
        decision.validate_against(&other_relations),
        Err(GenerationActivationDecisionV1Error::RelationshipMismatch)
    );

    let bytes = serde_json::to_vec(&decision).expect("decision JSON");
    assert!(bytes.len() < MAX_GENERATION_ACTIVATION_DECISION_JSON_BYTES);
    assert_eq!(
        GenerationActivationDecisionV1::from_json_bytes(&bytes, &relations).expect("decode"),
        decision
    );
    let debug = format!("{decision:?}");
    assert!(debug.contains("GenerationActivationDecisionV1"));
    assert!(debug.contains("Activate"));
    assert!(!debug.contains(request.as_str()));
}

#[test]
fn deactivate_decision_omits_target_identities_and_round_trips() {
    let request = super::digest("deactivate-request-1");
    let relations = GenerationActivationDecisionV1Relations::Deactivate {
        request_digest: &request,
    };
    let decision = GenerationActivationDecisionV1::new(&relations).expect("deactivate decision");
    assert_eq!(decision.action(), GenerationActivationActionV1::Deactivate);
    assert_eq!(decision.action().as_str(), "deactivate");
    assert_eq!(decision.generation_qualification_id(), None);
    assert_eq!(decision.target_generation_system_id(), None);
    assert_decision_preimage(&decision);
    decision.validate_against(&relations).expect("revalidate");

    let bytes = serde_json::to_vec(&decision).expect("decision JSON");
    assert_eq!(
        GenerationActivationDecisionV1::from_json_bytes(&bytes, &relations).expect("decode"),
        decision
    );
}

#[test]
fn decision_decoder_is_strict_bounded_and_canonical() {
    let (_, qualified) = qualified_record();
    let request = super::digest("activate-strict");
    let relations = GenerationActivationDecisionV1Relations::Activate {
        qualification_record: &qualified,
        request_digest: &request,
    };
    let decision = GenerationActivationDecisionV1::new(&relations).expect("decision");
    let bytes = serde_json::to_vec(&decision).expect("decision JSON");

    assert_eq!(MAX_GENERATION_ACTIVATION_DECISION_JSON_BYTES, 16_384);
    assert_eq!(MAX_GENERATION_ACTIVATION_DECISION_CANONICAL_BYTES, 4_096);
    assert_eq!(
        GenerationActivationDecisionV1::from_json_bytes(
            &vec![b' '; MAX_GENERATION_ACTIVATION_DECISION_JSON_BYTES + 1],
            &relations,
        ),
        Err(GenerationActivationDecisionV1Error::EncodedRecordTooLarge)
    );
    assert_eq!(
        GenerationActivationDecisionV1::from_json_bytes(b"{", &relations),
        Err(GenerationActivationDecisionV1Error::InvalidEncoding)
    );

    let mut unknown: Value = serde_json::from_slice(&bytes).expect("value");
    unknown["extra"] = Value::Bool(true);
    assert_eq!(
        decode_decision(&unknown, relations),
        Err(GenerationActivationDecisionV1Error::InvalidEncoding)
    );

    let text = String::from_utf8(bytes.clone()).expect("UTF-8");
    let spaced = format!(" {text}");
    assert_eq!(
        GenerationActivationDecisionV1::from_json_bytes(spaced.as_bytes(), &relations),
        Err(GenerationActivationDecisionV1Error::NonCanonicalEncoding)
    );

    let mut wrong_schema: Value = serde_json::from_slice(&bytes).expect("value");
    wrong_schema["schema_version"] = Value::from(2);
    assert_eq!(
        decode_decision(&wrong_schema, relations),
        Err(GenerationActivationDecisionV1Error::UnsupportedSchema)
    );

    let mut substituted: Value = serde_json::from_slice(&bytes).expect("value");
    substituted["request_digest"] = Value::String(super::digest("other").to_string());
    assert_eq!(
        decode_decision(&substituted, relations),
        Err(GenerationActivationDecisionV1Error::RelationshipMismatch)
    );
}

#[test]
fn active_binding_requires_activate_decision_and_matching_qualified_record() {
    let (rejected, qualified) = qualified_record();
    let request = super::digest("binding-activate");
    let activate =
        GenerationActivationDecisionV1::new(&GenerationActivationDecisionV1Relations::Activate {
            qualification_record: &qualified,
            request_digest: &request,
        })
        .expect("activate");
    let deactivate =
        GenerationActivationDecisionV1::new(&GenerationActivationDecisionV1Relations::Deactivate {
            request_digest: &request,
        })
        .expect("deactivate");

    assert_eq!(
        ActiveGenerationBindingV1::new(&ActiveGenerationBindingV1Relations {
            activation_decision: &deactivate,
            qualification_record: &qualified,
        }),
        Err(ActiveGenerationBindingV1Error::InvalidActivationAction)
    );
    assert_eq!(
        ActiveGenerationBindingV1::new(&ActiveGenerationBindingV1Relations {
            activation_decision: &activate,
            qualification_record: &rejected,
        }),
        Err(ActiveGenerationBindingV1Error::QualificationNotQualified)
    );

    let mut other_qualified = qualified.clone();
    other_qualified.id =
        GenerationQualificationId::from_canonical_bytes(b"different qualified identity");
    assert_eq!(
        ActiveGenerationBindingV1::new(&ActiveGenerationBindingV1Relations {
            activation_decision: &activate,
            qualification_record: &other_qualified,
        }),
        Err(ActiveGenerationBindingV1Error::RelationshipMismatch)
    );

    let relations = ActiveGenerationBindingV1Relations {
        activation_decision: &activate,
        qualification_record: &qualified,
    };
    let binding = ActiveGenerationBindingV1::new(&relations).expect("active binding");
    assert_eq!(binding.schema_version(), 1);
    assert_eq!(
        binding.generation_activation_decision_id(),
        activate.generation_activation_decision_id()
    );
    assert_eq!(
        binding.generation_qualification_id(),
        qualified.generation_qualification_id()
    );
    assert_eq!(
        binding.target_generation_system_id(),
        qualified.target_generation_system_id()
    );
    assert_binding_preimage(&binding);
    binding.validate_against(&relations).expect("revalidate");

    let bytes = serde_json::to_vec(&binding).expect("binding JSON");
    assert_eq!(MAX_ACTIVE_GENERATION_BINDING_JSON_BYTES, 16_384);
    assert_eq!(MAX_ACTIVE_GENERATION_BINDING_CANONICAL_BYTES, 4_096);
    assert_eq!(
        ActiveGenerationBindingV1::from_json_bytes(&bytes, &relations).expect("decode"),
        binding
    );
    assert_eq!(
        ActiveGenerationBindingV1::from_json_bytes(
            &vec![b' '; MAX_ACTIVE_GENERATION_BINDING_JSON_BYTES + 1],
            &relations,
        ),
        Err(ActiveGenerationBindingV1Error::EncodedRecordTooLarge)
    );
    assert_eq!(
        ActiveGenerationBindingV1::from_json_bytes(b"{", &relations),
        Err(ActiveGenerationBindingV1Error::InvalidEncoding)
    );
    let text = String::from_utf8(bytes.clone()).expect("UTF-8");
    assert_eq!(
        ActiveGenerationBindingV1::from_json_bytes(format!(" {text}").as_bytes(), &relations),
        Err(ActiveGenerationBindingV1Error::NonCanonicalEncoding)
    );
    let mut wrong_schema: Value = serde_json::from_slice(&bytes).expect("value");
    wrong_schema["schema_version"] = Value::from(2);
    assert_eq!(
        decode_binding(&wrong_schema, relations),
        Err(ActiveGenerationBindingV1Error::UnsupportedSchema)
    );
    let mut substituted: Value = serde_json::from_slice(&bytes).expect("value");
    substituted["generation_activation_decision_id"] =
        Value::String(super::digest("other decision").to_string());
    assert_eq!(
        decode_binding(&substituted, relations),
        Err(ActiveGenerationBindingV1Error::RelationshipMismatch)
    );

    let debug = format!("{binding:?}");
    assert!(debug.contains("ActiveGenerationBindingV1"));
    assert!(debug.contains(binding.active_generation_binding_id().digest().as_str()));
}

fn assert_decision_preimage(decision: &GenerationActivationDecisionV1) {
    let mut preimage = GENERATION_ACTIVATION_DECISION_ID_DOMAIN.to_vec();
    preimage.extend_from_slice(&decision.schema_version().to_be_bytes());
    preimage.push(match decision.action() {
        GenerationActivationActionV1::Activate => 1,
        GenerationActivationActionV1::Deactivate => 2,
    });
    preimage.extend_from_slice(decision.request_digest().as_str().as_bytes());
    if let Some(qualification_id) = decision.generation_qualification_id() {
        preimage.push(1);
        preimage.extend_from_slice(qualification_id.digest().as_str().as_bytes());
    } else {
        preimage.push(0);
    }
    if let Some(target_id) = decision.target_generation_system_id() {
        preimage.push(1);
        preimage.extend_from_slice(target_id.digest().as_str().as_bytes());
    } else {
        preimage.push(0);
    }
    assert_eq!(
        decision.generation_activation_decision_id().digest(),
        &Digest::sha256(&preimage)
    );
}

fn assert_binding_preimage(binding: &ActiveGenerationBindingV1) {
    let mut preimage = ACTIVE_GENERATION_BINDING_ID_DOMAIN.to_vec();
    preimage.extend_from_slice(&binding.schema_version().to_be_bytes());
    preimage.extend_from_slice(
        binding
            .generation_activation_decision_id()
            .digest()
            .as_str()
            .as_bytes(),
    );
    preimage.extend_from_slice(
        binding
            .generation_qualification_id()
            .digest()
            .as_str()
            .as_bytes(),
    );
    preimage.extend_from_slice(
        binding
            .target_generation_system_id()
            .digest()
            .as_str()
            .as_bytes(),
    );
    assert_eq!(
        binding.active_generation_binding_id().digest(),
        &Digest::sha256(&preimage)
    );
}

fn decode_decision(
    value: &Value,
    relations: GenerationActivationDecisionV1Relations<'_>,
) -> Result<GenerationActivationDecisionV1, GenerationActivationDecisionV1Error> {
    GenerationActivationDecisionV1::from_json_bytes(
        &serde_json::to_vec(value).expect("encoded decision value"),
        &relations,
    )
}

fn decode_binding(
    value: &Value,
    relations: ActiveGenerationBindingV1Relations<'_>,
) -> Result<ActiveGenerationBindingV1, ActiveGenerationBindingV1Error> {
    ActiveGenerationBindingV1::from_json_bytes(
        &serde_json::to_vec(value).expect("encoded binding value"),
        &relations,
    )
}
