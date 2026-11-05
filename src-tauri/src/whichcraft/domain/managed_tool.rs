use std::borrow::Cow;

use serde::{Deserialize, Serialize};

use super::ToolKind;
use crate::error::WhichcraftError;

const INTEGRATED: &[(ToolKind, &str, Option<&str>, &str)] = &[
    (ToolKind::Java, "java", Some("temurin"), "java"),
    (ToolKind::Node, "node", None, "node"),
    (ToolKind::Python, "python", Some("cpython"), "python"),
    (ToolKind::Go, "go", None, "go"),
    (
        ToolKind::Flutter,
        "vfox:jdx/vfox-flutter",
        None,
        "vfox-jdx-vfox-flutter",
    ),
];

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManagedToolRef {
    pub backend: String,
    pub distribution: Option<String>,
}

impl ManagedToolRef {
    pub fn integrated(kind: ToolKind) -> Result<Self, WhichcraftError> {
        INTEGRATED
            .iter()
            .find(|entry| entry.0 == kind)
            .map(|(_, backend, distribution, _)| Self {
                backend: (*backend).into(),
                distribution: distribution.map(str::to_owned),
            })
            .ok_or_else(|| {
                WhichcraftError::InvalidInput("Git install via Whichcraft is out of scope".into())
            })
    }

    pub fn integrated_kind(&self) -> Option<ToolKind> {
        INTEGRATED
            .iter()
            .find(|entry| entry.1 == self.backend)
            .map(|entry| entry.0)
    }

    pub fn install_directory(&self) -> Option<&str> {
        INTEGRATED
            .iter()
            .find(|entry| entry.1 == self.backend)
            .map(|entry| entry.3)
            .or_else(|| {
                self.backend.strip_prefix("core:").filter(|name| {
                    !name.is_empty()
                        && name
                            .bytes()
                            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
                })
            })
    }

    pub fn token<'a>(&self, version: &'a str) -> Cow<'a, str> {
        if self.backend == "java" && version.starts_with(|c: char| c.is_ascii_digit()) {
            return format!("temurin-{version}").into();
        }
        version.into()
    }

    pub fn accepts_release(&self, token: &str) -> bool {
        let safe = !token.is_empty()
            && token.bytes().any(|byte| byte.is_ascii_alphanumeric())
            && token
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-' | b'_' | b'+'));
        safe && match (self.backend.as_str(), self.distribution.as_deref()) {
            ("java", Some(distribution)) => token
                .strip_prefix(distribution)
                .and_then(|suffix| suffix.strip_prefix('-'))
                .is_some_and(|version| version.starts_with(|c: char| c.is_ascii_digit())),
            ("python", Some("cpython")) => token.starts_with(|c: char| c.is_ascii_digit()),
            ("python", Some("pypy")) => token.starts_with("pypy"),
            ("java" | "python", _) => false,
            _ => true,
        }
    }

    pub fn display_version<'a>(&self, token: &'a str) -> &'a str {
        if self.backend == "java" && self.distribution.as_deref() == Some("temurin") {
            token.strip_prefix("temurin-").unwrap_or(token)
        } else {
            token
        }
    }
}

/// The exact mise token from PyPy's Windows `--version` output.
pub fn pypy_release(output: &str) -> Option<String> {
    let (compat, build) = output.split_once("[PyPy ")?;
    let mut numbers = compat
        .trim_start_matches("Python ")
        .split_whitespace()
        .next()?
        .split('.');
    let major = numbers.next()?.parse::<u32>().ok()?;
    let minor = numbers.next()?.parse::<u32>().ok()?;
    let release = build.split_whitespace().next()?;
    Some(format!("pypy{major}.{minor}-{release}"))
}
