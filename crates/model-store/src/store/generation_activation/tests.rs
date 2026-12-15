use rewrite_model::{
    ActiveGenerationBindingV1, GenerationActivationDecisionV1,
    GenerationActivationDecisionV1Relations, GenerationQualificationInvalidationV1,
    GenerationQualificationInvalidationV1Relations,
};
use rewrite_types::Digest;

use super::{
    ActiveGenerationBindingV1ReadInput, GenerationActivationDecisionV1Input,
    GenerationActivationDecisionV1ReadInput, GenerationActivationV1TransactionError,
};
use crate::store::generation_qualification_invalidation::GenerationQualificationInvalidationV1Input;
use crate::store::generation_qualification_record::tests::support as rejected_qualification;
use crate::{StoreError, WriteDisposition};

#[path = "tests/cold.rs"]
mod cold;
#[path = "tests/support.rs"]
mod support;
use support::{QualifiedSession, activate_pair, qualified_session};

fn deactivate_decision(label: &str) -> GenerationActivationDecisionV1 {
    let request = Digest::sha256(label.as_bytes());
    GenerationActivationDecisionV1::new(&GenerationActivationDecisionV1Relations::Deactivate {
        request_digest: &request,
    })
    .expect("deactivate decision")
}

fn commit_activate(
    session: &mut QualifiedSession,
    decision: &GenerationActivationDecisionV1,
    binding: &ActiveGenerationBindingV1,
) -> WriteDisposition {
    session
        .store_mut()
        .transact_generation_activation_decision_v1(
            GenerationActivationDecisionV1Input::Activate { decision, binding },
            || Ok::<_, ()>(()),
        )
        .expect("activate transition")
}

fn commit_deactivate(
    session: &mut QualifiedSession,
    decision: &GenerationActivationDecisionV1,
    expected_binding: Option<&ActiveGenerationBindingV1>,
) -> WriteDisposition {
    session
        .store_mut()
        .transact_generation_activation_decision_v1(
            GenerationActivationDecisionV1Input::Deactivate {
                decision,
                expected_binding,
            },
            || Ok::<_, ()>(()),
        )
        .expect("deactivate transition")
}

#[test]
fn activate_replay_deactivate_and_reactivate_lifecycle() {
    let mut session = qualified_session(true);
    let (activate_1, binding_1) = activate_pair(&session.record, "activate-1");
    let deactivate_1 = deactivate_decision("deactivate-1");
    let (activate_2, binding_2) = activate_pair(&session.record, "activate-2");

    assert!(
        !session
            .store()
            .has_active_generation_binding_v1()
            .expect("empty check")
    );
    assert_eq!(
        session
            .store()
            .generation_activation_decision_v1(GenerationActivationDecisionV1ReadInput {
                decision: &activate_1,
            })
            .expect("absent decision"),
        None
    );
    assert_eq!(
        session
            .store()
            .active_generation_binding_v1(ActiveGenerationBindingV1ReadInput {
                binding: &binding_1,
            })
            .expect("absent binding"),
        None
    );
    assert_eq!(
        commit_activate(&mut session, &activate_1, &binding_1),
        WriteDisposition::Inserted
    );
    assert!(
        session
            .store()
            .has_active_generation_binding_v1()
            .expect("present check")
    );
    assert_eq!(
        session
            .store()
            .generation_activation_decision_v1(GenerationActivationDecisionV1ReadInput {
                decision: &activate_1,
            })
            .expect("read decision 1"),
        Some(activate_1.clone())
    );
    assert_eq!(
        session
            .store()
            .active_generation_binding_v1(ActiveGenerationBindingV1ReadInput {
                binding: &binding_1,
            })
            .expect("read binding 1"),
        Some(binding_1.clone())
    );
    assert_eq!(
        commit_activate(&mut session, &activate_1, &binding_1),
        WriteDisposition::AlreadyPresent
    );
    assert_eq!(
        commit_deactivate(&mut session, &deactivate_1, Some(&binding_1)),
        WriteDisposition::Inserted
    );
    assert!(
        !session
            .store()
            .has_active_generation_binding_v1()
            .expect("cleared check")
    );
    assert_eq!(
        commit_deactivate(&mut session, &deactivate_1, Some(&binding_1)),
        WriteDisposition::AlreadyPresent
    );
    assert_superseded_replays_fail(
        &mut session,
        &activate_1,
        &binding_1,
        &deactivate_1,
        &activate_2,
        &binding_2,
    );
}

fn assert_superseded_replays_fail(
    session: &mut QualifiedSession,
    activate_1: &GenerationActivationDecisionV1,
    binding_1: &ActiveGenerationBindingV1,
    deactivate_1: &GenerationActivationDecisionV1,
    activate_2: &GenerationActivationDecisionV1,
    binding_2: &ActiveGenerationBindingV1,
) {
    assert!(matches!(
        session
            .store_mut()
            .transact_generation_activation_decision_v1(
                GenerationActivationDecisionV1Input::Activate {
                    decision: activate_1,
                    binding: binding_1,
                },
                || Ok::<_, ()>(()),
            ),
        Err(GenerationActivationV1TransactionError::Store(
            StoreError::ImmutableConflict
        ))
    ));
    assert_eq!(
        commit_activate(session, activate_2, binding_2),
        WriteDisposition::Inserted
    );
    assert!(matches!(
        session
            .store_mut()
            .transact_generation_activation_decision_v1(
                GenerationActivationDecisionV1Input::Deactivate {
                    decision: deactivate_1,
                    expected_binding: Some(binding_1),
                },
                || Ok::<_, ()>(()),
            ),
        Err(GenerationActivationV1TransactionError::Store(
            StoreError::ImmutableConflict
        ))
    ));
    let stale_deactivate = deactivate_decision("stale-deactivate-binding-1");
    assert!(matches!(
        session
            .store_mut()
            .transact_generation_activation_decision_v1(
                GenerationActivationDecisionV1Input::Deactivate {
                    decision: &stale_deactivate,
                    expected_binding: Some(binding_1),
                },
                || Ok::<_, ()>(()),
            ),
        Err(GenerationActivationV1TransactionError::Store(
            StoreError::ImmutableConflict
        ))
    ));
    assert_eq!(
        session
            .store()
            .active_generation_binding_v1(ActiveGenerationBindingV1ReadInput { binding: binding_2 })
            .expect("superseding binding preserved"),
        Some(binding_2.clone())
    );
}

#[test]
fn missing_parent_invalidated_qualification_and_gates_fail_closed() {
    let mut missing = qualified_session(false);
    let (activate, binding) = activate_pair(&missing.record, "missing-parent");
    assert!(matches!(
        missing
            .store_mut()
            .transact_generation_activation_decision_v1(
                GenerationActivationDecisionV1Input::Activate {
                    decision: &activate,
                    binding: &binding,
                },
                || Ok::<_, ()>(()),
            ),
        Err(GenerationActivationV1TransactionError::Store(
            StoreError::MissingRecord
        ))
    ));

    let mut gated = qualified_session(true);
    let (activate, binding) = activate_pair(&gated.record, "gated");
    for fail_at in 1..=3 {
        let mut calls = 0;
        let error = gated
            .store_mut()
            .transact_generation_activation_decision_v1(
                GenerationActivationDecisionV1Input::Activate {
                    decision: &activate,
                    binding: &binding,
                },
                || {
                    calls += 1;
                    if calls == fail_at {
                        Err("stop")
                    } else {
                        Ok(())
                    }
                },
            )
            .expect_err("gate failure");
        assert_eq!(
            format!("{error:?}"),
            "GenerationActivationV1TransactionError::Gate"
        );
        assert_eq!(
            error.to_string(),
            "generation activation gate rejected the commit"
        );
        assert!(
            !gated
                .store()
                .has_active_generation_binding_v1()
                .expect("rolled back")
        );
    }

    commit_activate(&mut gated, &activate, &binding);
    let invalidation = GenerationQualificationInvalidationV1::new(
        &GenerationQualificationInvalidationV1Relations {
            qualification_record: &gated.record,
        },
    )
    .expect("invalidation");
    gated
        .store_mut()
        .transact_generation_qualification_invalidation_v1(
            GenerationQualificationInvalidationV1Input {
                invalidation: &invalidation,
            },
            || Ok::<_, ()>(()),
        )
        .expect("persist invalidation");
    assert!(matches!(
        gated
            .store()
            .active_generation_binding_v1(ActiveGenerationBindingV1ReadInput { binding: &binding }),
        Err(StoreError::InvalidActiveBinding)
    ));
    let (activate_after, binding_after) = activate_pair(&gated.record, "after-invalidation");
    assert!(matches!(
        gated
            .store_mut()
            .transact_generation_activation_decision_v1(
                GenerationActivationDecisionV1Input::Activate {
                    decision: &activate_after,
                    binding: &binding_after,
                },
                || Ok::<_, ()>(()),
            ),
        Err(GenerationActivationV1TransactionError::Store(
            StoreError::InvalidActiveBinding
        ))
    ));
    let deactivate_invalidated = deactivate_decision("deactivate-invalidated");
    assert_eq!(
        commit_deactivate(&mut gated, &deactivate_invalidated, Some(&binding)),
        WriteDisposition::Inserted
    );
    assert!(
        !gated
            .store()
            .has_active_generation_binding_v1()
            .expect("cleared invalidated binding")
    );
}

#[test]
fn rejected_qualification_cannot_be_activated_even_if_forced_in_store() {
    let mut rejected = rejected_qualification::session();
    rejected_qualification::commit(&mut rejected);
    let session = qualified_session(false);
    let (activate, binding) = activate_pair(&session.record, "cross-target");
    assert!(matches!(
        rejected.store.transact_generation_activation_decision_v1(
            GenerationActivationDecisionV1Input::Activate {
                decision: &activate,
                binding: &binding,
            },
            || Ok::<_, ()>(()),
        ),
        Err(GenerationActivationV1TransactionError::Store(
            StoreError::MissingRecord
        ))
    ));
}
