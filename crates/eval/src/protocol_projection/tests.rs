//! Unit tests for deterministic zero-network protocol plan projection.

use std::collections::BTreeSet;

use super::*;

#[test]
fn stage_one_smoke_suite_projects_eight_cases_and_three_deterministic_repetitions() {
    let first = project_stage_one_smoke_suite().expect("stage 1 smoke projects");
    let second = project_stage_one_smoke_suite().expect("projection is deterministic");
    assert_eq!(first, second);

    let plan = &first.suite_plan;
    assert_eq!(plan.cases.len(), 8);
    assert_eq!(plan.contracts.len(), 8);
    assert_eq!(plan.source_materials.len(), 8);
    assert_eq!(plan.suite.case_ids().len(), 8);
    assert_eq!(plan.clusters.len(), 8);

    for ((case, contract), material) in plan
        .cases
        .iter()
        .zip(&plan.contracts)
        .zip(&plan.source_materials)
    {
        contract
            .validate_case_manifest(case)
            .expect("contract matches case manifest");
        assert_eq!(&material.case_id, case.case_id());
        assert_eq!(material.case_key, case.case_key());
        let projected_eval = contract
            .project_evaluation_case(&material.source_bytes, "placeholder candidate")
            .expect("source material matches contract digest and UTF-8");
        assert_eq!(projected_eval.id, case.case_key());
        for term in contract.protected_terms() {
            assert!(
                projected_eval.source.contains(term),
                "protected term {term:?} must appear in smoke case {}",
                case.case_key()
            );
        }
    }

    assert_eq!(first.repetitions.len(), 3);
    assert_eq!(first.repetitions[0].order_kind, RepetitionOrderKind::Fixed);
    assert_eq!(
        first.repetitions[1].order_kind,
        RepetitionOrderKind::Reversed
    );
    assert_eq!(
        first.repetitions[2].order_kind,
        RepetitionOrderKind::Shuffled
    );

    let base_ids = plan.suite.case_ids();
    assert_eq!(first.repetitions[0].ordered_case_ids, base_ids);
    let reversed: Vec<_> = base_ids.iter().rev().cloned().collect();
    assert_eq!(first.repetitions[1].ordered_case_ids, reversed);

    let base_set: BTreeSet<_> = base_ids.iter().map(|id| id.digest().as_str()).collect();
    let shuffled_set: BTreeSet<_> = first.repetitions[2]
        .ordered_case_ids
        .iter()
        .map(|id| id.digest().as_str())
        .collect();
    assert_eq!(base_set, shuffled_set);
    assert_ne!(first.repetitions[2].ordered_case_ids, base_ids);
    assert_ne!(first.repetitions[2].ordered_case_ids, reversed);
}

#[test]
fn stage_two_and_full_checked_in_editorial_suites_project_cleanly() {
    let stage_two = project_stage_two_editorial_suite().expect("stage 2 editorial projects");
    let stage_two_again = project_stage_two_editorial_suite().expect("stage 2 is deterministic");
    assert_eq!(stage_two, stage_two_again);
    // editorial_quality_v1.json (20) + editorial_slop_v1.json (24) = 44 paired cases.
    assert_eq!(stage_two.cases.len(), 44);
    assert_eq!(stage_two.contracts.len(), 44);
    assert_eq!(stage_two.source_materials.len(), 44);
    assert_eq!(stage_two.suite.case_ids().len(), 44);

    let full = project_full_checked_in_editorial_suite().expect("full editorial projects");
    // 20 + 24 + 40 + 16 + 20 = 120 paired synthetic editorial cases.
    assert_eq!(full.cases.len(), 120);
    assert_eq!(full.contracts.len(), 120);
    assert_eq!(full.source_materials.len(), 120);
    assert_eq!(full.suite.case_ids().len(), 120);

    for ((case, contract), material) in full
        .cases
        .iter()
        .zip(&full.contracts)
        .zip(&full.source_materials)
    {
        contract
            .validate_case_manifest(case)
            .expect("editorial contract matches manifest");
        let projected = contract
            .project_evaluation_case(&material.source_bytes, "candidate")
            .expect("source material matches contract");
        assert_ne!(projected.protected_terms.len(), 0);
        for term in &projected.protected_terms {
            assert!(
                projected.source.contains(term),
                "derived protected term {term:?} must appear in case {}",
                case.case_key()
            );
        }
    }

    let reps = project_suite_repetitions(&stage_two.suite).expect("editorial repetitions");
    assert_eq!(reps.len(), 3);
    assert_eq!(reps[0].repetition.repetition_ordinal(), 0);
    assert_eq!(reps[1].repetition.repetition_ordinal(), 1);
    assert_eq!(reps[2].repetition.repetition_ordinal(), 2);
}

#[test]
fn rejects_empty_duplicate_and_oversized_editorial_projections() {
    let digest = Digest::sha256(b"test-protocol");
    assert_eq!(
        project_editorial_corpora_suite(digest.clone(), &[]),
        Err(ProtocolProjectionError::EmptySuite)
    );

    let quality = parse_editorial_corpus(EDITORIAL_QUALITY_CORPUS_JSON).expect("quality corpus");
    assert_eq!(
        project_editorial_corpora_suite(digest.clone(), &[quality.clone(), quality.clone()]),
        Err(ProtocolProjectionError::DuplicateCaseKey)
    );

    let oversized = vec![quality; 15]; // 15 * 20 = 300 > 256
    assert_eq!(
        project_editorial_corpora_suite(digest, &oversized),
        Err(ProtocolProjectionError::TooManyCases)
    );
}

#[test]
fn rejects_unsatisfiable_explicit_or_disjoint_reference_protected_terms() {
    let digest = Digest::sha256(b"test-unsatisfiable-terms");
    let template = parse_editorial_corpus(EDITORIAL_QUALITY_CORPUS_JSON).expect("quality corpus");
    let mut base_case = template.cases[0].clone();
    base_case.id = "custom-missing-explicit".to_owned();
    base_case.protected_terms = vec!["NotInSourceOrRef".to_owned()];
    let mut corpus = template.clone();
    corpus.cases = vec![base_case.clone()];
    assert_eq!(
        project_editorial_corpora_suite(digest.clone(), &[corpus]),
        Err(ProtocolProjectionError::MissingProtectedTerm)
    );

    let mut disjoint = base_case.clone();
    disjoint.id = "custom-disjoint-reference".to_owned();
    disjoint.protected_terms.clear();
    disjoint.source = "Alpha beta gamma.".to_owned();
    disjoint.reference_revision = Some("Delta epsilon zeta.".to_owned());
    let mut corpus = template.clone();
    corpus.cases = vec![disjoint];
    assert_eq!(
        project_editorial_corpora_suite(digest.clone(), &[corpus]),
        Err(ProtocolProjectionError::MissingProtectedTerm)
    );

    let mut unicode_case = base_case;
    unicode_case.id = "custom-unicode-anchor".to_owned();
    unicode_case.protected_terms.clear();
    unicode_case.source = "Résumé café naïve.".to_owned();
    unicode_case.reference_revision = Some("Résumé café updated.".to_owned());
    let mut corpus = template;
    corpus.cases = vec![unicode_case];
    let plan = project_editorial_corpora_suite(digest, &[corpus]).expect("unicode anchor projects");
    assert_eq!(plan.contracts[0].protected_terms(), &["Résumé".to_owned()]);
}
