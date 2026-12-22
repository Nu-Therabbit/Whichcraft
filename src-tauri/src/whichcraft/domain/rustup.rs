//! What rustup prints, and how to ask it without making it install a toolchain.

use regex::Regex;

/// Every rustup call gets this. rustup installs a missing active toolchain by default, even for
/// `toolchain list`: https://rust-lang.github.io/rustup/environment-variables.html
pub const NO_AUTO_INSTALL: (&str, &str) = ("RUSTUP_AUTO_INSTALL", "0");

/// Also set when running a compiler, and when asking for rustup's own version, because releases before 1.28.1 ignore
/// `NO_AUTO_INSTALL` and `rustup --version` looks up the active toolchain too. This variable comes
/// before every other choice, and a name that is not an official toolchain cannot be installed:
/// rustup stops at "is not installed" (`find_or_install_override_toolchain_or_default` in
/// src/config.rs of 1.23.1, 1.26.0 and 1.27.1).
pub const NO_TOOLCHAIN: (&str, &str) = ("RUSTUP_TOOLCHAIN", "whichcraft-version-check");

/// Whether the rustup that printed this `--version` output obeys `NO_AUTO_INSTALL`.
pub fn obeys_no_auto_install(version_output: &str) -> bool {
    let line = Regex::new(r"^rustup (\d+)\.(\d+)\.(\d+)(?: |$)").expect("a valid pattern");
    version_output
        .lines()
        .find_map(|text| line.captures(text.trim_end()))
        .and_then(|found| {
            let number = |i: usize| found[i].parse::<u64>().ok();
            Some((number(1)?, number(2)?, number(3)?))
        })
        .is_some_and(|version| version >= (1, 28, 1))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedToolchain {
    pub name: String,
    /// Its folder; for a linked toolchain, the folder the link leads to.
    pub path: String,
    pub active: bool,
    pub default: bool,
}

/// Reads `rustup toolchain list -v`; `None` when a line is not a toolchain, so that a changed
/// format is not half understood.
pub fn parse_toolchain_list(output: &str) -> Option<Vec<ListedToolchain>> {
    let line = Regex::new(
        r"^(?<name>\S.*?)(?: \((?<status>active, default|active|default)\))? (?<path>(?:[A-Za-z]:|\\\\).*)$",
    )
    .expect("a valid pattern");
    output
        .lines()
        .map(str::trim_end)
        // 1.28 prints this to stdout, later releases to stderr.
        .filter(|text| !text.is_empty() && *text != "no installed toolchains")
        .map(|text| {
            let found = line.captures(text)?;
            let status = found.name("status").map_or("", |m| m.as_str());
            Some(ListedToolchain {
                name: found["name"].into(),
                path: found["path"].into(),
                active: status.contains("active"),
                default: status.contains("default"),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listed(name: &str, path: &str, active: bool, default: bool) -> ListedToolchain {
        ListedToolchain {
            name: name.into(),
            path: path.into(),
            active,
            default,
        }
    }

    /// Captured from rustup 1.29.4 on the survey machine, 2026-12-22.
    #[test]
    fn a_captured_list_is_read() {
        let stable = r"C:\Users\me\.rustup\toolchains\stable-x86_64-pc-windows-msvc";
        let older = r"C:\Users\me\.rustup\toolchains\1.99.1-x86_64-pc-windows-msvc";
        assert_eq!(
            parse_toolchain_list(&format!(
                "stable-x86_64-pc-windows-msvc (active, default) {stable}\r\n1.99.1-x86_64-pc-windows-msvc {older}\r\n"
            )),
            Some(vec![
                listed("stable-x86_64-pc-windows-msvc", stable, true, true),
                listed("1.99.1-x86_64-pc-windows-msvc", older, false, false),
            ])
        );
    }

    #[test]
    fn a_linked_toolchain_with_an_odd_name_and_folder_is_read() {
        assert_eq!(
            parse_toolchain_list("my build (active) D:\\rust (new)\\stage1\nsrv \\\\srv\\rust\n"),
            Some(vec![
                listed("my build", r"D:\rust (new)\stage1", true, false),
                listed("srv", r"\\srv\rust", false, false),
            ])
        );
    }

    #[test]
    fn no_toolchains_is_an_empty_list_and_other_text_is_not_a_list() {
        assert_eq!(parse_toolchain_list(""), Some(vec![]));
        assert_eq!(
            parse_toolchain_list("no installed toolchains\n"),
            Some(vec![])
        );
        assert_eq!(parse_toolchain_list("error: something\n"), None);
        // Without -v there are no folders to look in.
        assert_eq!(parse_toolchain_list("stable (default)\n"), None);
    }

    #[test]
    fn only_rustup_1_28_1_and_later_obey_no_auto_install() {
        for (output, obeys) in [
            ("rustup 1.29.4 (373310ae7 2026-12-15)\n", true),
            ("rustup 1.28.1 (f9edccde0 2025-03-05)\n", true),
            ("rustup 2.0.0\n", true),
            ("rustup 1.28.0 (6e19fbec7 2025-03-02)\n", false),
            ("rustup 1.9.9 (1 2018-01-01)\n", false),
            ("rustc 1.99.1 (58cf8f9c3 2026-10-13)\n", false),
            ("", false),
        ] {
            assert_eq!(obeys_no_auto_install(output), obeys, "{output}");
        }
    }
}
