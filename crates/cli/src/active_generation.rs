//! Read-only schema-20 active generation inspection DTOs and text rendering.

use std::fmt::Write as _;

use rewrite_app::{
    GenerationBindingInspection, LegacyV1GenerationBindingSummary, Schema20ActiveGenerationState,
};
use serde::Serialize;

/// Redacted read-only summary of schema-20 active generation state and any
/// historical inactive legacy v1 generation binding.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub(crate) struct ActiveGenerationSummary {
    pub(crate) status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) invalidation_status: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) active_generation_binding_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) generation_activation_decision_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) generation_qualification_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) target_generation_system_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) artifact_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) legacy_v1_generation_binding: Option<LegacyV1GenerationSummary>,
}

/// Redacted summary of a historical legacy v1 generation binding.
///
/// Legacy v1 generation bindings are permanently deauthorized and never active.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub(crate) struct LegacyV1GenerationSummary {
    pub(crate) status: &'static str,
    pub(crate) artifact_id: String,
    pub(crate) qualification_id: String,
}

impl LegacyV1GenerationSummary {
    fn from_summary(summary: &LegacyV1GenerationBindingSummary) -> Self {
        Self {
            status: "inactive_deauthorized",
            artifact_id: summary.artifact_id.digest().as_str().to_owned(),
            qualification_id: summary.qualification_id.digest().as_str().to_owned(),
        }
    }
}

impl ActiveGenerationSummary {
    /// Builds an empty absent summary with no historical legacy v1 row.
    #[cfg(test)]
    pub(crate) const fn absent() -> Self {
        Self {
            status: "absent",
            invalidation_status: None,
            active_generation_binding_id: None,
            generation_activation_decision_id: None,
            generation_qualification_id: None,
            target_generation_system_id: None,
            artifact_id: None,
            legacy_v1_generation_binding: None,
        }
    }

    /// Converts a cold repository inspection into a redacted CLI summary.
    pub(crate) fn from_inspection(inspection: &GenerationBindingInspection) -> Self {
        let legacy_v1_generation_binding = inspection
            .legacy_v1_generation
            .as_ref()
            .map(LegacyV1GenerationSummary::from_summary);
        match &inspection.schema_20 {
            Schema20ActiveGenerationState::Absent => Self {
                status: "absent",
                invalidation_status: None,
                active_generation_binding_id: None,
                generation_activation_decision_id: None,
                generation_qualification_id: None,
                target_generation_system_id: None,
                artifact_id: None,
                legacy_v1_generation_binding,
            },
            Schema20ActiveGenerationState::Active(snapshot) => Self {
                status: "present",
                invalidation_status: Some("not_invalidated"),
                active_generation_binding_id: Some(
                    snapshot
                        .active_generation_binding_id()
                        .digest()
                        .as_str()
                        .to_owned(),
                ),
                generation_activation_decision_id: Some(
                    snapshot
                        .generation_activation_decision_id()
                        .digest()
                        .as_str()
                        .to_owned(),
                ),
                generation_qualification_id: Some(
                    snapshot
                        .generation_qualification_id()
                        .digest()
                        .as_str()
                        .to_owned(),
                ),
                target_generation_system_id: Some(
                    snapshot
                        .target_generation_system_id()
                        .digest()
                        .as_str()
                        .to_owned(),
                ),
                artifact_id: Some(
                    snapshot
                        .generation_system()
                        .model_artifact_id()
                        .digest()
                        .as_str()
                        .to_owned(),
                ),
                legacy_v1_generation_binding,
            },
            Schema20ActiveGenerationState::Invalidated {
                active_generation_binding_id,
                generation_activation_decision_id,
                generation_qualification_id,
                target_generation_system_id,
            } => Self {
                status: "invalidated",
                invalidation_status: Some("invalidated"),
                active_generation_binding_id: Some(
                    active_generation_binding_id.digest().as_str().to_owned(),
                ),
                generation_activation_decision_id: Some(
                    generation_activation_decision_id
                        .digest()
                        .as_str()
                        .to_owned(),
                ),
                generation_qualification_id: Some(
                    generation_qualification_id.digest().as_str().to_owned(),
                ),
                target_generation_system_id: Some(
                    target_generation_system_id.digest().as_str().to_owned(),
                ),
                artifact_id: None,
                legacy_v1_generation_binding,
            },
            Schema20ActiveGenerationState::Corrupt => Self {
                status: "corrupt",
                invalidation_status: Some("unknown"),
                active_generation_binding_id: None,
                generation_activation_decision_id: None,
                generation_qualification_id: None,
                target_generation_system_id: None,
                artifact_id: None,
                legacy_v1_generation_binding,
            },
        }
    }

    /// Appends canonical plain-text status lines to `text`.
    pub(crate) fn write_text(&self, text: &mut String) {
        writeln!(text, "active_generation: {}", self.status)
            .expect("writing to a String cannot fail");
        if let Some(invalidation_status) = self.invalidation_status {
            writeln!(
                text,
                "active_generation_invalidation_status: {invalidation_status}"
            )
            .expect("writing to a String cannot fail");
        }
        if let Some(binding_id) = &self.active_generation_binding_id {
            writeln!(text, "active_generation_binding_id: {binding_id}")
                .expect("writing to a String cannot fail");
        }
        if let Some(decision_id) = &self.generation_activation_decision_id {
            writeln!(
                text,
                "active_generation_activation_decision_id: {decision_id}"
            )
            .expect("writing to a String cannot fail");
        }
        if let Some(qualification_id) = &self.generation_qualification_id {
            writeln!(
                text,
                "active_generation_qualification_id: {qualification_id}"
            )
            .expect("writing to a String cannot fail");
        }
        if let Some(system_id) = &self.target_generation_system_id {
            writeln!(text, "active_generation_system_id: {system_id}")
                .expect("writing to a String cannot fail");
        }
        if let Some(artifact_id) = &self.artifact_id {
            writeln!(text, "active_generation_artifact_id: {artifact_id}")
                .expect("writing to a String cannot fail");
        }
        if let Some(legacy) = &self.legacy_v1_generation_binding {
            writeln!(text, "legacy_v1_generation_binding: {}", legacy.status)
                .expect("writing to a String cannot fail");
            writeln!(
                text,
                "legacy_v1_generation_artifact_id: {}",
                legacy.artifact_id
            )
            .expect("writing to a String cannot fail");
            writeln!(
                text,
                "legacy_v1_generation_qualification_id: {}",
                legacy.qualification_id
            )
            .expect("writing to a String cannot fail");
        }
    }
}

#[cfg(test)]
mod tests {
    use rewrite_app::{
        GenerationBindingInspection, LegacyV1GenerationBindingSummary,
        Schema20ActiveGenerationState,
    };
    use rewrite_model::{
        ActiveGenerationBindingId, ArtifactId, GenerationActivationDecisionId,
        GenerationQualificationId, GenerationSystemId, QualificationId,
    };
    use rewrite_types::Digest;

    use super::ActiveGenerationSummary;

    #[test]
    fn absent_without_legacy_omits_optional_fields() {
        let summary = ActiveGenerationSummary::from_inspection(&GenerationBindingInspection {
            schema_20: Schema20ActiveGenerationState::Absent,
            legacy_v1_generation: None,
        });
        let json = serde_json::to_value(&summary).expect("serialize");
        assert_eq!(json, serde_json::json!({ "status": "absent" }));
        let mut text = String::new();
        summary.write_text(&mut text);
        assert_eq!(text, "active_generation: absent\n");
    }

    #[test]
    fn legacy_only_reports_absent_and_inactive_deauthorized() {
        let artifact_id = ArtifactId::from_digest(Digest::sha256(b"legacy-art"));
        let qualification_id = QualificationId::from_digest(Digest::sha256(b"legacy-qual"));
        let summary = ActiveGenerationSummary::from_inspection(&GenerationBindingInspection {
            schema_20: Schema20ActiveGenerationState::Absent,
            legacy_v1_generation: Some(LegacyV1GenerationBindingSummary {
                artifact_id: artifact_id.clone(),
                qualification_id: qualification_id.clone(),
            }),
        });
        let json = serde_json::to_value(&summary).expect("serialize");
        assert_eq!(json["status"], "absent");
        assert_eq!(
            json["legacy_v1_generation_binding"]["status"],
            "inactive_deauthorized"
        );
        assert_eq!(
            json["legacy_v1_generation_binding"]["artifact_id"],
            artifact_id.digest().as_str()
        );
        assert_eq!(
            json["legacy_v1_generation_binding"]["qualification_id"],
            qualification_id.digest().as_str()
        );
        let mut text = String::new();
        summary.write_text(&mut text);
        assert!(text.contains("active_generation: absent\n"));
        assert!(text.contains("legacy_v1_generation_binding: inactive_deauthorized\n"));
    }

    #[test]
    fn invalidated_and_corrupt_states_render_distinctly() {
        let active_generation_binding_id: ActiveGenerationBindingId =
            serde_json::from_value(serde_json::json!(Digest::sha256(b"bind").as_str()))
                .expect("binding id");
        let generation_activation_decision_id: GenerationActivationDecisionId =
            serde_json::from_value(serde_json::json!(Digest::sha256(b"dec").as_str()))
                .expect("decision id");
        let generation_qualification_id: GenerationQualificationId =
            serde_json::from_value(serde_json::json!(Digest::sha256(b"qual").as_str()))
                .expect("qualification id");
        let target_generation_system_id: GenerationSystemId =
            serde_json::from_value(serde_json::json!(Digest::sha256(b"sys").as_str()))
                .expect("system id");
        let invalidated = ActiveGenerationSummary::from_inspection(&GenerationBindingInspection {
            schema_20: Schema20ActiveGenerationState::Invalidated {
                active_generation_binding_id,
                generation_activation_decision_id,
                generation_qualification_id,
                target_generation_system_id,
            },
            legacy_v1_generation: None,
        });
        let json = serde_json::to_value(&invalidated).expect("serialize");
        assert_eq!(json["status"], "invalidated");
        assert_eq!(json["invalidation_status"], "invalidated");
        assert!(json["target_generation_system_id"].is_string());
        let mut text = String::new();
        invalidated.write_text(&mut text);
        assert!(text.contains("active_generation: invalidated\n"));
        assert!(text.contains("active_generation_invalidation_status: invalidated\n"));

        let corrupt = ActiveGenerationSummary::from_inspection(&GenerationBindingInspection {
            schema_20: Schema20ActiveGenerationState::Corrupt,
            legacy_v1_generation: None,
        });
        let corrupt_json = serde_json::to_value(&corrupt).expect("serialize");
        assert_eq!(corrupt_json["status"], "corrupt");
        assert_eq!(corrupt_json["invalidation_status"], "unknown");
    }
}
