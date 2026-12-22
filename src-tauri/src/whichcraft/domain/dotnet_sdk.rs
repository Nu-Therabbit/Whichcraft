//! What `dotnet --list-sdks` prints, and which SDK is the newest.

use std::cmp::Ordering;

use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DotnetSdk {
    pub version: String,
    /// The folder that holds this version's folder.
    pub path: String,
}

/// The SDKs, newest first; empty when only runtimes are installed, `None` when the text is not a
/// list of SDKs. Outside Visual Studio and without a `global.json`, the newest one is used,
/// pre-releases included: https://learn.microsoft.com/dotnet/core/tools/global-json
pub fn parse_sdk_list(output: &str) -> Option<Vec<DotnetSdk>> {
    let mut sdks = output
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let (version, path) = line.trim_end().strip_suffix(']')?.split_once(" [")?;
            let starts_with_a_number = version.starts_with(|c: char| c.is_ascii_digit());
            (starts_with_a_number && !version.contains(' ')).then(|| DotnetSdk {
                version: version.into(),
                path: path.into(),
            })
        })
        .collect::<Option<Vec<_>>>()?;
    sdks.sort_by(|a, b| compare_versions(&b.version, &a.version));
    Some(sdks)
}

/// Semantic Versioning's order, in which `10.0.100-rc.2` comes before `10.0.100`.
fn compare_versions(a: &str, b: &str) -> Ordering {
    let split = |version: &str| -> (Vec<u64>, Option<String>) {
        let version = version.split('+').next().unwrap_or_default();
        let (release, pre) = match version.split_once('-') {
            Some((release, pre)) => (release, Some(pre.to_string())),
            None => (version, None),
        };
        let numbers = release.split('.').map(|n| n.parse().unwrap_or(0));
        (numbers.collect(), pre)
    };
    let ((a, a_pre), (b, b_pre)) = (split(a), split(b));
    a.cmp(&b).then_with(|| match (a_pre, b_pre) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(a), Some(b)) => compare_pre_releases(&a, &b),
    })
}

fn compare_pre_releases(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a.split('.'), b.split('.'));
    loop {
        let (a, b) = match (a.next(), b.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(a), Some(b)) => (a, b),
        };
        let order = match (a.parse::<u64>(), b.parse::<u64>()) {
            (Ok(a), Ok(b)) => a.cmp(&b),
            (Ok(_), Err(_)) => Ordering::Less,
            (Err(_), Ok(_)) => Ordering::Greater,
            (Err(_), Err(_)) => a.cmp(b),
        };
        if order != Ordering::Equal {
            return order;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn versions(output: &str) -> Vec<String> {
        let sdks = parse_sdk_list(output).unwrap();
        sdks.into_iter().map(|sdk| sdk.version).collect()
    }

    /// Captured on the survey machine, 2026-12-22.
    #[test]
    fn a_captured_list_is_read() {
        assert_eq!(
            parse_sdk_list("10.0.405 [C:\\Program Files\\dotnet\\sdk]\r\n"),
            Some(vec![DotnetSdk {
                version: "10.0.405".into(),
                path: r"C:\Program Files\dotnet\sdk".into(),
            }])
        );
    }

    #[test]
    fn the_newest_comes_first_by_version_order_not_by_letters() {
        let list = [
            "9.0.308",
            "10.0.99",
            "10.0.100-rc.2.25502.107",
            "10.0.100",
            "10.0.100-rc.10.1",
            "10.0.100-preview.7.1",
        ]
        .map(|v| format!("{v} [C:\\dotnet\\sdk]\n"))
        .concat();
        assert_eq!(
            versions(&list),
            [
                "10.0.100",
                "10.0.100-rc.10.1",
                "10.0.100-rc.2.25502.107",
                "10.0.100-preview.7.1",
                "10.0.99",
                "9.0.308",
            ]
        );
    }

    #[test]
    fn a_newer_pre_release_wins_over_an_older_release() {
        assert_eq!(
            versions("10.0.405 [C:\\d]\n11.0.100-preview.1.2 [C:\\d]\n")[0],
            "11.0.100-preview.1.2"
        );
    }

    #[test]
    fn no_sdk_is_an_empty_list_and_other_text_is_not_a_list() {
        assert_eq!(parse_sdk_list("\r\n"), Some(vec![]));
        assert_eq!(parse_sdk_list("The command could not be loaded\n"), None);
        assert_eq!(parse_sdk_list("error [C:\\d]\n"), None);
        assert_eq!(parse_sdk_list("10.0.405 [C:\\d]\nsomething else\n"), None);
    }
}
