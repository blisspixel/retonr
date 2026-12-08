//! End-to-end activation, deactivation, supersession, invalidation, and tamper
//! checks for schema-20 verified generation activation authority.

use rewrite_model::{
    ActiveGenerationBindingV1, ActiveGenerationBindingV1Relations, GenerationActivationActionV1,
    GenerationActivationDecisionV1, GenerationActivationDecisionV1Relations,
    GenerationQualificationInvalidationV1, GenerationQualificationInvalidationV1Relations,
};
use rewrite_model_store::{GenerationActivationDecisionV1Input, WriteDisposition};
use rewrite_types::{CancellationToken, Digest};

use crate::generation_qualification_preregistration::GenerationQualificationPreregistrationRepository;
use crate::{
    VerifiedGenerationActivationCompiler, VerifiedGenerationActivationError,
    VerifiedGenerationQualification,
};

pub(super) fn exercise_verified_activation(
    repository: &mut GenerationQualificationPreregistrationRepository,
    verified: VerifiedGenerationQualification<'_, '_, '_, '_>,
    connection: &rusqlite::Connection,
    cancellation: &CancellationToken,
) {
    assert!(
        !repository
            .has_active_generation_binding()
            .expect("slot empty")
    );

    let activate_one = Digest::sha256(b"eval-activation-request-1");
    let (mut active, disposition) = VerifiedGenerationActivationCompiler::activate(
        repository,
        verified,
        &activate_one,
        cancellation,
    )
    .expect("verified generation activation succeeds");
    assert_eq!(disposition, WriteDisposition::Inserted);
    assert!(
        repository
            .has_active_generation_binding()
            .expect("slot populated")
    );
    assert_eq!(
        repository
            .read_generation_activation_decision(active.activation_decision())
            .expect("readback decision"),
        Some(active.activation_decision().clone())
    );
    assert_eq!(
        active.active_binding().generation_qualification_id(),
        active.qualification_record().generation_qualification_id()
    );
    assert_eq!(
        active.active_binding().target_generation_system_id(),
        active.target_generation_system().generation_system_id()
    );
    assert_eq!(
        active.qualification().qualification_record(),
        active.qualification_record()
    );
    assert!(format!("{active:?}").contains("VerifiedGenerationActivation"));

    active
        .revalidate(repository, cancellation)
        .expect("active binding revalidates cleanly");

    let cancelled = CancellationToken::new();
    cancelled.cancel();
    assert_eq!(
        active.revalidate(repository, &cancelled),
        Err(VerifiedGenerationActivationError::Cancelled)
    );

    let deactivate_one = Digest::sha256(b"eval-deactivation-request-1");
    let (deactivation_decision, deactivate_disposition, qualification) = active
        .deactivate(repository, &deactivate_one, cancellation)
        .expect("deactivation clears slot 1");
    assert_eq!(deactivate_disposition, WriteDisposition::Inserted);
    assert_eq!(
        deactivation_decision.action(),
        GenerationActivationActionV1::Deactivate
    );
    assert!(
        !repository
            .has_active_generation_binding()
            .expect("slot empty after deactivate")
    );

    exercise_supersession_invalidation_and_tamper(
        repository,
        qualification,
        connection,
        cancellation,
    );
}

fn exercise_supersession_invalidation_and_tamper(
    repository: &mut GenerationQualificationPreregistrationRepository,
    qualification: VerifiedGenerationQualification<'_, '_, '_, '_>,
    connection: &rusqlite::Connection,
    cancellation: &CancellationToken,
) {
    let activate_two = Digest::sha256(b"eval-activation-request-2");
    let (mut reactivated, _) = VerifiedGenerationActivationCompiler::activate(
        repository,
        qualification,
        &activate_two,
        cancellation,
    )
    .expect("fresh activation succeeds after deactivation");

    let qualification_record = reactivated.qualification_record().clone();
    let superseding_request = Digest::sha256(b"eval-activation-request-3");
    let superseding_decision =
        GenerationActivationDecisionV1::new(&GenerationActivationDecisionV1Relations::Activate {
            qualification_record: &qualification_record,
            request_digest: &superseding_request,
        })
        .expect("superseding decision");
    let superseding_binding = ActiveGenerationBindingV1::new(&ActiveGenerationBindingV1Relations {
        activation_decision: &superseding_decision,
        qualification_record: &qualification_record,
    })
    .expect("superseding binding");
    repository
        .persist_generation_activation(
            GenerationActivationDecisionV1Input::Activate {
                decision: &superseding_decision,
                binding: &superseding_binding,
            },
            cancellation,
        )
        .expect("superseding activation commits");

    assert_eq!(
        reactivated.revalidate(repository, cancellation),
        Err(VerifiedGenerationActivationError::DurableVerification)
    );

    let stale_deactivate = Digest::sha256(b"stale-deactivate-attempt");
    assert_eq!(
        reactivated
            .deactivate(repository, &stale_deactivate, cancellation)
            .err(),
        Some(VerifiedGenerationActivationError::Conflict)
    );
    assert_eq!(
        repository
            .read_active_generation_binding(&superseding_binding)
            .expect("superseding binding remains intact"),
        Some(superseding_binding.clone())
    );

    let invalidation = GenerationQualificationInvalidationV1::new(
        &GenerationQualificationInvalidationV1Relations {
            qualification_record: &qualification_record,
        },
    )
    .expect("invalidation record");
    let invalidation_json = serde_json::to_vec(&invalidation).expect("canonical invalidation");
    connection
        .execute(
            "INSERT INTO generation_qualification_invalidations (
                generation_qualification_invalidation_id,
                generation_qualification_id,
                canonical_json
             ) VALUES (?1, ?2, ?3)",
            rusqlite::params![
                invalidation
                    .generation_qualification_invalidation_id()
                    .digest()
                    .as_str(),
                invalidation.generation_qualification_id().digest().as_str(),
                invalidation_json,
            ],
        )
        .expect("insert invalidation row");
    assert_eq!(
        repository.read_active_generation_binding(&superseding_binding),
        Err(crate::generation_qualification_preregistration::ActivationRepositoryError::QualificationInvalidated)
    );

    connection
        .execute("DELETE FROM generation_qualification_invalidations", [])
        .expect("clear invalidation for tamper check");
    connection
        .execute(
            "UPDATE generation_qualification_records SET status = 'rejected'
             WHERE generation_qualification_id = ?1",
            [superseding_binding
                .generation_qualification_id()
                .digest()
                .as_str()],
        )
        .expect("tamper qualification status");
    assert_eq!(
        repository.read_active_generation_binding(&superseding_binding),
        Err(crate::generation_qualification_preregistration::ActivationRepositoryError::DurableVerification)
    );
}
