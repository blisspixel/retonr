use std::fmt::Write as _;

use rewrite_app::{ArtifactInventoryReport, RegisteredArtifactInspection};
use rewrite_model::{ArtifactManifest, LicenseRecord};
use serde::Serialize;

use super::{ModelOutput, RegisteredBytesSummary, partition_binding_roles, role_name};
use crate::active_generation::ActiveGenerationSummary;
use crate::contract::ArtifactSelectionDto;
use crate::render::escape_inline_for_display;

impl ModelOutput {
    pub(crate) fn list(
        report: ArtifactInventoryReport,
        active_generation: ActiveGenerationSummary,
    ) -> Self {
        let artifacts: Vec<_> = report
            .registered
            .into_iter()
            .map(ListedArtifact::from_inspection)
            .collect();
        let mut text = format!("registered: {}\n", artifacts.len());
        active_generation.write_text(&mut text);
        for artifact in &artifacts {
            writeln!(
                text,
                "artifact {} generation={} bytes={} status={} roles={} qualified={}",
                artifact.selection.artifact_id,
                artifact.selection.installation_generation,
                artifact.byte_size,
                artifact.bytes.name(),
                join_roles(&artifact.active_roles),
                artifact.qualified
            )
            .expect("writing to a String cannot fail");
            if !artifact.legacy_inactive_roles.is_empty() {
                writeln!(
                    text,
                    "legacy_inactive_roles {} roles={}",
                    artifact.selection.artifact_id,
                    join_roles(&artifact.legacy_inactive_roles),
                )
                .expect("writing to a String cannot fail");
            }
        }
        let result = ListResult {
            active_generation,
            artifacts,
        };
        Self {
            value: serde_json::to_value(result).expect("list DTO serialization is infallible"),
            text,
            findings: false,
        }
    }

    pub(crate) fn inspect(
        entry: RegisteredArtifactInspection,
        active_generation: ActiveGenerationSummary,
    ) -> Self {
        let artifact = InspectedArtifact::from_inspection(entry, active_generation);
        let mut text = format!(
            "artifact_id: {}\ninstallation_generation: {}\nbyte_size: {}\nbytes: {}\nactive_roles: {}\nqualified: {}\nqualification: {}\nformat: {}\nfamily: {}\n",
            artifact.selection.artifact_id,
            artifact.selection.installation_generation,
            artifact.byte_size,
            artifact.bytes.name(),
            join_roles(&artifact.active_roles),
            artifact.qualified,
            artifact.qualification,
            escape_inline_for_display(&artifact.declared.format),
            escape_inline_for_display(&artifact.declared.family),
        );
        if !artifact.legacy_inactive_roles.is_empty() {
            writeln!(
                text,
                "legacy_inactive_roles: {}",
                join_roles(&artifact.legacy_inactive_roles)
            )
            .expect("writing to a String cannot fail");
        }
        artifact.active_generation.write_text(&mut text);
        if let Some(architecture) = &artifact.declared.architecture {
            writeln!(
                text,
                "architecture: {}",
                escape_inline_for_display(architecture)
            )
            .expect("writing to a String cannot fail");
        }
        if let Some(quantization) = &artifact.declared.quantization {
            writeln!(
                text,
                "quantization: {}",
                escape_inline_for_display(quantization)
            )
            .expect("writing to a String cannot fail");
        }
        for license in &artifact.declared.licenses {
            writeln!(
                text,
                "license {} identifier={}",
                escape_inline_for_display(&license.component),
                escape_inline_for_display(&license.identifier)
            )
            .expect("writing to a String cannot fail");
        }
        writeln!(
            text,
            "declared_roles: {}\ndeclared_languages: {}",
            join_roles(&artifact.declared.roles),
            join_values(&artifact.declared.languages)
        )
        .expect("writing to a String cannot fail");
        if let Some(context_tokens) = &artifact.declared.context_tokens {
            writeln!(text, "declared_context_tokens: {context_tokens}")
                .expect("writing to a String cannot fail");
        }
        Self {
            value: serde_json::to_value(artifact).expect("inspect DTO serialization is infallible"),
            text,
            findings: false,
        }
    }
}

#[derive(Serialize)]
struct ListResult {
    active_generation: ActiveGenerationSummary,
    artifacts: Vec<ListedArtifact>,
}

#[derive(Serialize)]
struct ListedArtifact {
    selection: ArtifactSelectionDto,
    byte_size: String,
    bytes: RegisteredBytesSummary,
    active_roles: Vec<&'static str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    legacy_inactive_roles: Vec<&'static str>,
    qualified: bool,
}

impl ListedArtifact {
    fn from_inspection(entry: RegisteredArtifactInspection) -> Self {
        let (active_roles, legacy_inactive_roles) = partition_binding_roles(&entry.active_bindings);
        Self {
            selection: ArtifactSelectionDto::from(&entry.installation),
            byte_size: entry.manifest.byte_size.to_string(),
            bytes: RegisteredBytesSummary::from(entry.bytes),
            active_roles,
            legacy_inactive_roles,
            qualified: false,
        }
    }
}

#[derive(Serialize)]
struct InspectedArtifact {
    selection: ArtifactSelectionDto,
    byte_size: String,
    bytes: RegisteredBytesSummary,
    active_roles: Vec<&'static str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    legacy_inactive_roles: Vec<&'static str>,
    qualified: bool,
    qualification: &'static str,
    active_generation: ActiveGenerationSummary,
    declared: DeclaredInspection,
}

impl InspectedArtifact {
    fn from_inspection(
        entry: RegisteredArtifactInspection,
        active_generation: ActiveGenerationSummary,
    ) -> Self {
        let (active_roles, legacy_inactive_roles) = partition_binding_roles(&entry.active_bindings);
        Self {
            selection: ArtifactSelectionDto::from(&entry.installation),
            byte_size: entry.manifest.byte_size.to_string(),
            declared: DeclaredInspection::from_manifest(&entry.manifest),
            bytes: RegisteredBytesSummary::from(entry.bytes),
            active_roles,
            legacy_inactive_roles,
            qualified: false,
            qualification: "absent",
            active_generation,
        }
    }
}

#[derive(Serialize)]
struct DeclaredInspection {
    format: String,
    family: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    architecture: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    quantization: Option<String>,
    licenses: Vec<LicenseInspection>,
    roles: Vec<&'static str>,
    languages: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    context_tokens: Option<String>,
}

impl DeclaredInspection {
    fn from_manifest(manifest: &ArtifactManifest) -> Self {
        Self {
            format: manifest.format.clone(),
            family: manifest.family.clone(),
            architecture: manifest.architecture.clone(),
            quantization: manifest.quantization.clone(),
            licenses: manifest
                .licenses
                .iter()
                .map(LicenseInspection::from_record)
                .collect(),
            roles: manifest
                .declared_capabilities
                .roles
                .iter()
                .copied()
                .map(role_name)
                .collect(),
            languages: manifest.declared_capabilities.languages.clone(),
            context_tokens: manifest
                .declared_capabilities
                .context_tokens
                .map(|value| value.to_string()),
        }
    }
}

#[derive(Serialize)]
struct LicenseInspection {
    component: String,
    identifier: String,
}

impl LicenseInspection {
    fn from_record(record: &LicenseRecord) -> Self {
        Self {
            component: record.component.clone(),
            identifier: record.identifier.clone(),
        }
    }
}

fn join_roles(roles: &[&str]) -> String {
    if roles.is_empty() {
        "none".to_owned()
    } else {
        roles.join(",")
    }
}

fn join_values(values: &[String]) -> String {
    if values.is_empty() {
        "none".to_owned()
    } else {
        values
            .iter()
            .map(|value| escape_inline_for_display(value))
            .collect::<Vec<_>>()
            .join(",")
    }
}

#[cfg(test)]
mod tests {
    use rewrite_app::{
        ArtifactInstallationKey, RegisteredArtifactBytes, RegisteredArtifactInspection,
    };
    use rewrite_model::{
        ARTIFACT_MANIFEST_SCHEMA_VERSION, ArtifactId, ArtifactManifest, ArtifactRole,
        ArtifactSource, DeclaredCapabilities, LicenseRecord,
    };
    use rewrite_types::Digest;
    use serde_json::Value;

    use super::{InspectedArtifact, ModelOutput};
    use crate::active_generation::ActiveGenerationSummary;

    fn fixture_entry() -> RegisteredArtifactInspection {
        let digest = Digest::sha256(b"private model bytes for catalog tests");
        let manifest = ArtifactManifest {
            schema_version: ARTIFACT_MANIFEST_SCHEMA_VERSION,
            artifact_id: ArtifactId::from_digest(digest.clone()),
            source: ArtifactSource {
                origin: "private/provider/model".to_owned(),
                revision: "secret-revision".to_owned(),
            },
            artifact_digest: digest.clone(),
            byte_size: 32,
            format: "gguf".to_owned(),
            family: "private-family".to_owned(),
            architecture: Some("transformer".to_owned()),
            quantization: Some("q4".to_owned()),
            tokenizer: None,
            licenses: vec![LicenseRecord {
                component: "weights".to_owned(),
                identifier: "Apache-2.0".to_owned(),
                text_digest: Digest::sha256(b"license"),
            }],
            declared_capabilities: DeclaredCapabilities {
                roles: vec![ArtifactRole::Generation],
                languages: vec!["en".to_owned()],
                context_tokens: Some(8_192),
            },
        };
        RegisteredArtifactInspection {
            manifest,
            installation: ArtifactInstallationKey::new(ArtifactId::from_digest(digest), 1)
                .expect("positive generation"),
            active_bindings: Vec::new(),
            bytes: RegisteredArtifactBytes::Verified,
        }
    }

    #[test]
    fn inspect_reports_declared_facts_without_source_locators_or_qualification() {
        let encoded = serde_json::to_value(InspectedArtifact::from_inspection(
            fixture_entry(),
            ActiveGenerationSummary::absent(),
        ))
        .expect("serialize inspect DTO");
        assert_eq!(encoded["qualified"], false);
        assert_eq!(encoded["qualification"], "absent");
        assert_eq!(encoded["declared"]["family"], "private-family");
        assert_eq!(encoded["declared"]["format"], "gguf");
        assert_eq!(
            encoded["declared"]["roles"],
            serde_json::json!(["generation"])
        );
        assert_eq!(encoded["bytes"]["status"], "verified");
        let dump = encoded.to_string();
        assert!(!dump.contains("private/provider"));
        assert!(!dump.contains("secret-revision"));
        assert!(!dump.contains("origin"));
        assert!(!dump.contains("revision"));
        assert_eq!(encoded.get("source"), None);
        assert!(
            matches!(encoded["declared"].get("licenses"), Some(Value::Array(items)) if !items.is_empty())
        );
    }

    #[test]
    fn inspect_text_neutralizes_untrusted_manifest_metadata() {
        let ordinary_line_count =
            ModelOutput::inspect(fixture_entry(), ActiveGenerationSummary::absent())
                .text
                .lines()
                .count();
        let mut entry = fixture_entry();
        entry.manifest.family = "family\u{202e}".to_owned();
        entry.manifest.licenses[0].component = "weights\nnext".to_owned();
        let output = ModelOutput::inspect(entry, ActiveGenerationSummary::absent());
        assert!(output.text.contains("family\\u{202e}"));
        assert!(output.text.contains("weights\\nnext"));
        assert!(!output.text.contains('\u{202e}'));
        assert_eq!(output.text.lines().count(), ordinary_line_count);
    }
}
