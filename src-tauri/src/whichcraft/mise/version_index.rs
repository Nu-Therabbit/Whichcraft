use std::collections::HashMap;
use std::io::Read;
use std::time::Duration;

use serde::Deserialize;

use crate::error::WhichcraftError;

const INDEX_URL: &str = "https://mise-versions.jdx.dev/data/index.v1.json";
const MAX_BYTES: u64 = 4 * 1024 * 1024;

#[derive(Deserialize)]
struct Index {
    format: u32,
    tools: HashMap<String, ToolEntry>,
}

#[derive(Deserialize)]
struct ToolEntry {
    latest: Option<String>,
}

pub(super) fn fetch_latest() -> Result<HashMap<String, String>, WhichcraftError> {
    let response = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(6))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .and_then(|client| client.get(INDEX_URL).send())
        .and_then(reqwest::blocking::Response::error_for_status)
        .map_err(|error| WhichcraftError::InvalidInput(format!("mise versions index: {error}")))?;
    let mut bytes = Vec::new();
    response.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(WhichcraftError::InvalidInput(
            "mise versions index is too large".into(),
        ));
    }
    parse_latest(&bytes)
}

fn parse_latest(bytes: &[u8]) -> Result<HashMap<String, String>, WhichcraftError> {
    let index: Index = serde_json::from_slice(bytes)?;
    if index.format != 1 {
        return Err(WhichcraftError::InvalidInput(
            "unsupported mise versions index format".into(),
        ));
    }
    Ok(index
        .tools
        .into_iter()
        .filter_map(|(short, entry)| {
            entry
                .latest
                .filter(|version| {
                    !version.trim().is_empty()
                        && version.len() <= 128
                        && !version.chars().any(char::is_control)
                })
                .map(|version| (short, version))
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_summary_versions_from_the_versioned_index() {
        let index = br#"{"format":1,"tools":{"bun":{"latest":"1.4.4","versions":[]},"jq":{},"zig":{"latest":null}}}"#;
        assert_eq!(
            parse_latest(index).unwrap(),
            HashMap::from([("bun".into(), "1.4.4".into())]),
        );
        assert!(parse_latest(br#"{"format":2,"tools":{}}"#).is_err());
    }
}
