use std::path::PathBuf;

use crate::error::MiseInstallFailure;
use serde::{Deserialize, Serialize};

use super::managed_tool::ManagedToolRef;
use super::ToolKind;

// Qualified on Windows with the pinned engine (mise-tool-catalog/qualification.md).
const ADDITIONAL_CORE: &[&str] = &["bun", "deno", "dotnet", "zig"];
const JAVA_DISTRIBUTIONS: &[&str] = &[
    "temurin",
    "zulu",
    "corretto",
    "liberica",
    "microsoft",
    "openjdk",
    "oracle",
    "sapmachine",
    "semeru-openj9",
];

#[derive(Debug, Clone, Deserialize)]
pub struct RegistryEntry {
    pub short: String,
    pub backends: Vec<String>,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub aliases: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogTool {
    pub short: String,
    pub backends: Vec<String>,
    pub description: String,
    pub aliases: Vec<String>,
    pub integrated: Option<ToolKind>,
    pub tool_ref: Option<ManagedToolRef>,
    pub distributions: Vec<&'static str>,
    pub unavailable: Option<UnavailableReason>,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum UnavailableReason {
    OtherToolchain,
    UnpinnedPlugin,
    UnverifiedSource,
    Windows,
}

impl From<RegistryEntry> for CatalogTool {
    fn from(entry: RegistryEntry) -> Self {
        let integrated = match entry.short.as_str() {
            "java" => Some(ToolKind::Java),
            "node" => Some(ToolKind::Node),
            "python" => Some(ToolKind::Python),
            "go" => Some(ToolKind::Go),
            "flutter" => Some(ToolKind::Flutter),
            _ => None,
        };
        let tool_ref = integrated
            .and_then(|tool| ManagedToolRef::integrated(tool).ok())
            .or_else(|| {
                entry
                    .backends
                    .iter()
                    .find(|id| {
                        id.strip_prefix("core:")
                            .is_some_and(|name| ADDITIONAL_CORE.contains(&name))
                    })
                    .map(|id| ManagedToolRef {
                        backend: id.clone(),
                        distribution: None,
                    })
            });
        let unavailable = tool_ref.is_none().then(|| {
            match entry
                .backends
                .first()
                .and_then(|id| id.split_once(':'))
                .map(|(family, _)| family)
            {
                Some("npm" | "pypi" | "cargo" | "go" | "gem" | "conda" | "spm") => {
                    UnavailableReason::OtherToolchain
                }
                Some("vfox" | "asdf") => UnavailableReason::UnpinnedPlugin,
                Some("core") => UnavailableReason::Windows,
                _ => UnavailableReason::UnverifiedSource,
            }
        });
        let distributions = match integrated {
            Some(ToolKind::Java) => JAVA_DISTRIBUTIONS.to_vec(),
            Some(ToolKind::Python) => vec!["cpython", "pypy"],
            _ => Vec::new(),
        };
        Self {
            short: entry.short,
            backends: entry.backends,
            description: entry.description,
            aliases: entry.aliases,
            integrated,
            tool_ref,
            distributions,
            unavailable,
        }
    }
}

pub fn generic_inventory_ref(key: &str) -> Option<ManagedToolRef> {
    let backend = if ADDITIONAL_CORE.contains(&key) {
        format!("core:{key}")
    } else {
        key.to_owned()
    };
    let known = backend
        .strip_prefix("core:")
        .is_some_and(|name| ADDITIONAL_CORE.contains(&name));
    let aqua = backend
        .strip_prefix("aqua:")
        .and_then(|repo| repo.split_once('/'))
        .is_some_and(|(owner, repo)| {
            [owner, repo].into_iter().all(|part| {
                !part.is_empty()
                    && part.trim_matches('.') != ""
                    && part
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
            })
        });
    (known || aqua).then_some(ManagedToolRef {
        backend,
        distribution: None,
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManagedInstallation {
    pub tool_ref: ManagedToolRef,
    pub version: String,
    pub root: PathBuf,
    pub store: PathBuf,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogVersion {
    pub version: String,
    pub token: String,
    pub installed_root: Option<PathBuf>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogInstallRequest {
    pub short: String,
    pub distribution: Option<String>,
    pub version: String,
    pub store: PathBuf,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum CatalogInstallResult {
    Installed {
        root: PathBuf,
    },
    AlreadyInstalled {
        root: PathBuf,
    },
    Failed {
        reason: MiseInstallFailure,
        message: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tool(short: &str, backends: &[&str]) -> CatalogTool {
        RegistryEntry {
            short: short.into(),
            backends: backends.iter().map(|b| (*b).into()).collect(),
            description: String::new(),
            aliases: vec![],
        }
        .into()
    }

    fn reason(short: &str, backends: &[&str]) -> Option<String> {
        tool(short, backends)
            .unavailable
            .map(|reason| format!("{reason:?}"))
    }

    #[test]
    fn registry_json_parses_with_optional_fields_missing() {
        let entries: Vec<RegistryEntry> = serde_json::from_str(
            r#"[{"short":"bun","backends":["core:bun"]},{"short":"jq","backends":["aqua:jqlang/jq"],"description":"JSON","aliases":["jq-cli"]}]"#,
        )
        .unwrap();
        assert_eq!(entries[0].description, "");
        assert!(entries[0].aliases.is_empty());
        assert_eq!(entries[1].aliases, ["jq-cli"]);
    }

    #[test]
    fn eligible_core_tools_are_installable_and_others_name_their_reason() {
        let bun = tool("bun", &["core:bun"]);
        assert_eq!(bun.tool_ref.unwrap().backend, "core:bun");
        assert!(bun.unavailable.is_none() && bun.integrated.is_none());

        assert_eq!(
            reason("claude-code", &["npm:@anthropic-ai/claude-code"]).as_deref(),
            Some("OtherToolchain")
        );
        assert_eq!(
            reason("black", &["pipx:black"]).as_deref(),
            Some("UnverifiedSource")
        );
        assert_eq!(
            reason("serf", &["cargo:serf"]).as_deref(),
            Some("OtherToolchain")
        );
        assert_eq!(
            reason("lua", &["vfox:version-fox/vfox-lua"]).as_deref(),
            Some("UnpinnedPlugin")
        );
        assert_eq!(
            reason("kotlin", &["asdf:asdf-community/asdf-kotlin"]).as_deref(),
            Some("UnpinnedPlugin")
        );
        assert_eq!(
            reason("jq", &["aqua:jqlang/jq"]).as_deref(),
            Some("UnverifiedSource")
        );
        assert_eq!(reason("ruby", &["core:ruby"]).as_deref(), Some("Windows"));
        assert_eq!(reason("mystery", &[]).as_deref(), Some("UnverifiedSource"));
    }

    #[test]
    fn a_row_installs_through_its_eligible_alternative_backend() {
        let bun = tool("bun", &["aqua:oven-sh/bun", "core:bun"]);
        assert_eq!(bun.tool_ref.unwrap().backend, "core:bun");
        assert!(bun.unavailable.is_none());
    }

    #[test]
    fn integrated_tools_resolve_to_their_pinned_refs() {
        let flutter = tool("flutter", &["vfox:jdx/vfox-flutter"]);
        assert_eq!(flutter.integrated, Some(ToolKind::Flutter));
        assert_eq!(flutter.tool_ref.unwrap().backend, "vfox:jdx/vfox-flutter");
        assert!(flutter.unavailable.is_none());

        let java = tool("java", &["core:java"]);
        assert_eq!(java.integrated, Some(ToolKind::Java));
        assert_eq!(java.distributions.first(), Some(&"temurin"));
        assert!(java
            .distributions
            .iter()
            .all(|d| !d.contains("jre") && !d.contains("javafx")));

        let python = tool("python", &["core:python"]);
        assert_eq!(python.distributions, ["cpython", "pypy"]);
        assert!(tool("node", &["core:node"]).distributions.is_empty());
    }

    #[test]
    fn generic_inventory_accepts_only_the_enabled_backends() {
        assert_eq!(generic_inventory_ref("bun").unwrap().backend, "core:bun");
        assert_eq!(
            generic_inventory_ref("core:deno").unwrap().backend,
            "core:deno"
        );
        assert!(generic_inventory_ref("aqua:jqlang/jq").is_some());
        assert!(generic_inventory_ref("aqua:a/b/c").is_none());
        assert!(generic_inventory_ref("aqua:../evil").is_none());
        assert!(generic_inventory_ref("ruby").is_none());
        assert!(generic_inventory_ref("node").is_none());
    }
}
