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
