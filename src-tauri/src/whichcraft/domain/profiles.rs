//! Profiles: named sets of pinned tool versions, and which installation a pin means (F-4, F-5).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::error::WhichcraftError;

use super::installation::{ToolInstallation, ToolInstallationView};
use super::managed_tool::{pypy_release, ManagedToolRef};
use super::tool::ToolKind;
use super::versions::{release_numbers, RemoteVersion};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProfileToolPin {
    pub tool: ToolKind,
    pub vendor: String,
    pub version: String,
    pub preferred_root: Option<PathBuf>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ToolProfile {
    pub id: String,
    pub name: String,
    pub tools: Vec<ProfileToolPin>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileMatchStatus {
    pub profile: ToolProfile,
    pub matches_effective: bool,
    pub unavailable: Vec<ProfileToolPin>,
}

/// A pin with no installation on this machine, and what Whichcraft could install for it (F-3).
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MissingPin {
    pub pin: ProfileToolPin,
    /// The version to install, as the remote list spells it; `None` when Whichcraft cannot.
    pub install_version: Option<String>,
    pub download_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<&'static str>,
}

pub fn tool_ref_for_pin(pin: &ProfileToolPin) -> Option<ManagedToolRef> {
    let mut tool = ManagedToolRef::integrated(pin.tool).ok()?;
    let vendor = pin.vendor.to_ascii_lowercase();
    match pin.tool {
        ToolKind::Java => {
            let distribution = match vendor.as_str() {
                value if value.contains("adoptium") || value.contains("temurin") => "temurin",
                "azul systems" | "azul systems, inc." => "zulu",
                "amazon.com inc." => "corretto",
                "bellsoft" => "liberica",
                "microsoft" => "microsoft",
                "sap se" => "sapmachine",
                "ibm corporation" => "semeru-openj9",
                _ => return None,
            };
            tool.distribution = Some(distribution.into());
        }
        ToolKind::Python => match vendor.as_str() {
            "pypy" => tool.distribution = Some("pypy".into()),
            "cpython" => {}
            _ => return None,
        },
        _ => {}
    }
    Some(tool)
}

/// The release the pin means, using an exact managed token when available.
pub fn remote_for_pin(pin: &ProfileToolPin, remote: &[RemoteVersion]) -> Option<String> {
    let tool = tool_ref_for_pin(pin)?;
    if tool.distribution.as_deref() == Some("pypy") {
        return remote
            .iter()
            .find(|release| release.version == pin.version)
            .map(|release| release.version.clone());
    }
    let managed_token = pin
        .preferred_root
        .as_deref()
        .filter(|root| {
            root.parent().is_some_and(|path| {
                path.ends_with(std::path::Path::new("_mise/data/installs/java"))
            })
        })
        .and_then(|root| root.file_name())
        .and_then(|name| name.to_str());
    if let Some(token) = managed_token {
        return remote
            .iter()
            .find(|release| tool.accepts_release(token) && tool.token(&release.version) == token)
            .map(|release| release.version.clone());
    }
    let wanted = release_numbers(pin.tool, &pin.version)?;
    let prefix = tool
        .distribution
        .as_ref()
        .filter(|_| pin.tool == ToolKind::Java)
        .map(|distribution| format!("{distribution}-"));
    let numbered: Vec<(Vec<u64>, &String)> = remote
        .iter()
        .filter_map(|r| {
            let token = tool.token(&r.version);
            if !tool.accepts_release(&token) {
                return None;
            }
            let version = prefix
                .as_deref()
                .and_then(|prefix| token.strip_prefix(prefix))
                .unwrap_or(&token);
            Some((release_numbers(pin.tool, version)?, &r.version))
        })
        .collect();
    numbered
        .iter()
        .find(|(n, _)| *n == wanted)
        .or_else(|| {
            numbered
                .iter()
                .filter(|(n, _)| n.len() >= 3 && wanted.starts_with(n))
                .max_by(|a, b| a.0.cmp(&b.0))
        })
        .map(|(_, v)| (*v).clone())
}

/// Missing pins of a profile with what to install for each.
pub fn missing_pins(
    unavailable: &[ProfileToolPin],
    remote: impl Fn(&ManagedToolRef) -> Result<Vec<RemoteVersion>, WhichcraftError>,
    size: impl Fn(&ManagedToolRef, &str) -> Option<u64>,
) -> Result<Vec<MissingPin>, WhichcraftError> {
    unavailable
        .iter()
        .map(|pin| {
            let tool = tool_ref_for_pin(pin);
            let install_version = match &tool {
                Some(tool) => remote_for_pin(pin, &remote(tool)?),
                None => None,
            };
            Ok(MissingPin {
                download_bytes: tool
                    .as_ref()
                    .zip(install_version.as_deref())
                    .and_then(|(tool, version)| size(tool, version)),
                pin: pin.clone(),
                install_version,
                reason: is_legacy_python_pin(pin).then_some("legacyPython"),
            })
        })
        .collect()
}

/// Whether a pin refers to this installation: same tool, vendor and full version, and either no
/// remembered root or that one.
pub fn pin_means(pin: &ProfileToolPin, inst: &ToolInstallation) -> bool {
    if is_legacy_python_pin(pin) {
        return legacy_version_matches(pin, inst)
            && matches!(inst.vendor.as_str(), "CPython" | "PyPy")
            && pin.preferred_root.as_ref() == Some(&inst.root);
    }
    pin.tool == inst.tool
        && pin.vendor.eq_ignore_ascii_case(&inst.vendor)
        && pin.version == inst.version
        && pin.preferred_root.as_ref().is_none_or(|r| *r == inst.root)
}

fn is_legacy_python_pin(pin: &ProfileToolPin) -> bool {
    pin.tool == ToolKind::Python && pin.vendor.eq_ignore_ascii_case("Python")
}

fn legacy_version_matches(pin: &ProfileToolPin, inst: &ToolInstallation) -> bool {
    inst.tool == ToolKind::Python
        && (pin.version == inst.version
            || pypy_release(&pin.version).is_some_and(|version| version == inst.version))
}

pub fn profiles_possibly_using(
    profiles: &[ToolProfile],
    installation: &ToolInstallation,
    existing: &[ToolInstallationView],
) -> Vec<String> {
    profiles
        .iter()
        .filter(|profile| {
            profile.tools.iter().any(|pin| {
                is_legacy_python_pin(pin)
                    && legacy_version_matches(pin, installation)
                    && !existing
                        .iter()
                        .any(|entry| entry.available && pin_means(pin, &entry.installation))
            })
        })
        .map(|profile| profile.name.clone())
        .collect()
}

/// Names of the profiles with a pin that means `inst` (F-5).
pub fn profiles_using(profiles: &[ToolProfile], inst: &ToolInstallation) -> Vec<String> {
    profiles
        .iter()
        .filter(|p| p.tools.iter().any(|pin| pin_means(pin, inst)))
        .map(|p| p.name.clone())
        .collect()
}

/// Points every pin that means `from` at `to` instead (F-5). Returns the names of the profiles
/// that changed.
pub fn repoint_profiles(
    profiles: &mut [ToolProfile],
    from: &ToolInstallation,
    to: &ToolInstallation,
) -> Vec<String> {
    let mut changed = Vec::new();
    for profile in profiles.iter_mut() {
        let mut touched = false;
        for pin in profile.tools.iter_mut() {
            if pin_means(pin, from) {
                *pin = ProfileToolPin {
                    tool: to.tool,
                    vendor: to.vendor.clone(),
                    version: to.version.clone(),
                    preferred_root: Some(to.root.clone()),
                };
                touched = true;
            }
        }
        if touched {
            changed.push(profile.name.clone());
        }
    }
    changed
}

/// Finds the installation a pin means: same vendor and full version, preferring the remembered
/// root when several match. Anything else counts as unavailable; there is no fallback.
pub fn resolve_pin(
    installs: &[ToolInstallationView],
    pin: &ProfileToolPin,
) -> Option<ToolInstallationView> {
    if is_legacy_python_pin(pin) {
        return installs
            .iter()
            .find(|view| view.available && pin_means(pin, &view.installation))
            .cloned();
    }
    let matching: Vec<&ToolInstallationView> = installs
        .iter()
        .filter(|v| {
            v.available
                && v.installation.vendor.eq_ignore_ascii_case(&pin.vendor)
                && v.installation.version == pin.version
        })
        .collect();
    pin.preferred_root
        .as_ref()
        .and_then(|root| matching.iter().find(|v| &v.installation.root == root))
        .or_else(|| matching.first())
        .map(|v| (*v).clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pin(tool: ToolKind, vendor: &str, version: &str, root: Option<PathBuf>) -> ProfileToolPin {
        ProfileToolPin {
            tool,
            vendor: vendor.into(),
            version: version.into(),
            preferred_root: root,
        }
    }
    fn remote(versions: &[&str]) -> Vec<RemoteVersion> {
        versions
            .iter()
            .map(|v| RemoteVersion {
                version: (*v).into(),
                download_bytes: None,
                install_bytes: None,
            })
            .collect()
    }

    #[test]
    fn missing_pins_map_to_the_release_whichcraft_would_install() {
        let java = remote(&["17.0.20+8", "21.0.12+101.0.LTS"]);
        assert_eq!(
            remote_for_pin(
                &pin(ToolKind::Java, "Eclipse Adoptium", "21.0.12", None),
                &java
            )
            .as_deref(),
            Some("21.0.12+101.0.LTS")
        );
        assert_eq!(
            remote_for_pin(
                &pin(ToolKind::Java, "Eclipse Adoptium", "17.0.20.1", None),
                &java
            )
            .as_deref(),
            Some("17.0.20+8")
        );
        assert_eq!(
            remote_for_pin(
                &pin(ToolKind::Java, "JetBrains s.r.o.", "21.0.12", None),
                &java
            ),
            None,
            "only Temurin installs"
        );
        assert_eq!(
            remote_for_pin(
                &pin(ToolKind::Node, "Node.js", "20.19.0", None),
                &remote(&["20.19.0", "22.23.4"])
            )
            .as_deref(),
            Some("20.19.0")
        );
        assert_eq!(
            remote_for_pin(
                &pin(ToolKind::Node, "Node.js", "20.19.9", None),
                &remote(&["20.19.0"])
            ),
            None
        );

        let unavailable = vec![
            pin(ToolKind::Node, "Node.js", "20.19.0", None),
            pin(ToolKind::Git, "Git", "2.55.0", None),
        ];
        let missing = missing_pins(
            &unavailable,
            |_| Ok(remote(&["20.19.0"])),
            |_, _| Some(30_000_000),
        )
        .unwrap();
        assert_eq!(missing[0].install_version.as_deref(), Some("20.19.0"));
        assert_eq!(missing[0].download_bytes, Some(30_000_000));
        assert_eq!(missing[1].install_version, None, "Git is switch-only");
        assert_eq!(missing[1].download_bytes, None);
    }

    #[test]
    fn repointing_moves_only_pins_that_mean_the_old_installation() {
        let old = ToolInstallation {
            tool: ToolKind::Java,
            vendor: "Eclipse Adoptium".into(),
            version: "21.0.12".into(),
            root: "C:\\old".into(),
            managed: true,
        };
        let new = ToolInstallation {
            tool: ToolKind::Java,
            vendor: "Eclipse Adoptium".into(),
            version: "21.0.13".into(),
            root: "C:\\new".into(),
            managed: true,
        };
        let mut profiles = vec![
            ToolProfile {
                id: "a".into(),
                name: "Android".into(),
                tools: vec![pin(ToolKind::Java, "Eclipse Adoptium", "21.0.12", None)],
            },
            ToolProfile {
                id: "b".into(),
                name: "Other copy".into(),
                tools: vec![pin(
                    ToolKind::Java,
                    "Eclipse Adoptium",
                    "21.0.12",
                    Some("C:\\elsewhere".into()),
                )],
            },
            ToolProfile {
                id: "c".into(),
                name: "Web".into(),
                tools: vec![pin(ToolKind::Node, "Node.js", "22.23.4", None)],
            },
        ];
        assert_eq!(
            profiles_using(&profiles, &old),
            vec!["Android"],
            "a pin at another root means another copy"
        );
        let changed = repoint_profiles(&mut profiles, &old, &new);
        assert_eq!(changed, vec!["Android"]);
        assert_eq!(
            profiles[0].tools[0],
            pin(
                ToolKind::Java,
                "Eclipse Adoptium",
                "21.0.13",
                Some("C:\\new".into())
            )
        );
        assert_eq!(profiles[1].tools[0].version, "21.0.12");
    }

    #[test]
    fn legacy_python_pins_require_root_evidence_for_apply_and_repoint() {
        let installation = |vendor: &str, root: &str| ToolInstallationView {
            installation: ToolInstallation {
                tool: ToolKind::Python,
                vendor: vendor.into(),
                version: "3.12.15".into(),
                root: root.into(),
                managed: true,
            },
            selected: false,
            effective: false,
            available: true,
            installer_kind: super::super::InstallerKind::ManagedByWhichcraft,
            mismatch_reason: None,
        };
        let cp = installation("CPython", r"C:\cp");
        let py = installation("PyPy", r"C:\py");
        let available = [cp.clone(), py.clone()];
        let profiles = [
            Some(cp.installation.root.clone()),
            Some(py.installation.root.clone()),
            Some(r"C:\gone".into()),
            None,
        ]
        .into_iter()
        .enumerate()
        .map(|(index, root)| ToolProfile {
            id: index.to_string(),
            name: index.to_string(),
            tools: vec![pin(ToolKind::Python, "Python", "3.12.15", root)],
        })
        .collect::<Vec<_>>();
        assert_eq!(
            resolve_pin(&available, &profiles[0].tools[0])
                .unwrap()
                .installation
                .vendor,
            "CPython"
        );
        assert_eq!(
            resolve_pin(&available, &profiles[1].tools[0])
                .unwrap()
                .installation
                .vendor,
            "PyPy"
        );
        assert!(resolve_pin(&available, &profiles[2].tools[0]).is_none());
        assert!(resolve_pin(&available, &profiles[3].tools[0]).is_none());
        assert_eq!(profiles_using(&profiles, &cp.installation), ["0"]);
        assert_eq!(
            profiles_possibly_using(&profiles, &cp.installation, &available),
            ["2", "3"]
        );
        let mut moved = profiles.clone();
        let new = installation("CPython", r"C:\new");
        assert_eq!(
            repoint_profiles(&mut moved, &cp.installation, &new.installation),
            ["0"]
        );
        assert_eq!(moved[0].tools[0].vendor, "CPython");
        assert_eq!(moved[1..], profiles[1..]);
    }

    #[test]
    fn managed_zulu_pin_uses_its_release_token_and_oracle_is_ambiguous() {
        let releases = remote(&["zulu-21.54.109.0", "oracle-21.0.12.1"]);
        let zulu = pin(
            ToolKind::Java,
            "Azul Systems, Inc.",
            "21.0.13.0.3",
            Some(r"C:\store\_mise\data\installs\java\zulu-21.54.109.0".into()),
        );
        assert_eq!(
            remote_for_pin(&zulu, &releases).as_deref(),
            Some("zulu-21.54.109.0")
        );
        assert!(remote_for_pin(
            &pin(ToolKind::Java, "Oracle Corporation", "21.0.12.1", None),
            &releases
        )
        .is_none());
    }
}
