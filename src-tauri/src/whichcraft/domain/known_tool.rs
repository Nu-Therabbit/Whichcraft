//! Developer tools Whichcraft recognises on PATH but does not manage (Inventory Only). Adding one
//! is adding a line here; it does not become a `ToolKind`.

use regex::Regex;

use crate::whichcraft::domain::rustup::{NO_AUTO_INSTALL, NO_TOOLCHAIN};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KnownTool {
    /// Stable key for the UI.
    pub id: &'static str,
    /// The product's own name, which is never translated.
    pub name: &'static str,
    /// The commands it is recognised by. The first one found on PATH stands for the tool.
    pub commands: &'static [&'static str],
    pub version: VersionSource,
}

/// How the version behind a command is found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionSource {
    Command(VersionCheck),
    /// rustup's commands stand for whichever toolchain it picks and can install one when run, so
    /// its toolchains are read instead. The check is for one toolchain's own compiler, and for a
    /// Rust that did not come from rustup.
    RustToolchains(VersionCheck),
    /// `dotnet --version` depends on the folder it runs in, and `dotnet.exe` itself carries the
    /// version of the host, so the SDKs are listed instead.
    DotnetSdks,
}

/// A command that only prints a version, and what that looks like.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VersionCheck {
    pub args: &'static [&'static str],
    /// Variables that stop the tool from downloading or reporting anything while it is asked.
    pub env: &'static [(&'static str, &'static str)],
    /// The output line that holds the version, as a regular expression with `{v}` for the version.
    line: &'static str,
}

/// Variables for every program run to find a version. The file on PATH can be a shim of mise or aqua, which install
/// a missing tool by default: https://mise.jdx.dev/configuration/settings.html#auto_install and
/// https://aquaproj.github.io/docs/reference/lazy-install
pub const QUIET_SHIMS: &[(&str, &str)] = &[
    ("MISE_AUTO_INSTALL", "false"),
    ("AQUA_DISABLE_LAZY_INSTALL", "true"),
];

impl VersionCheck {
    /// The version `output` names, or `None` when it does not look as expected.
    pub fn read(&self, output: &str) -> Option<String> {
        let line = self
            .line
            .replace("{v}", r"(?<version>\d+\.\d+[0-9A-Za-z.+-]*)");
        let line = Regex::new(&line).expect("the patterns in KNOWN_TOOLS are valid");
        output
            .lines()
            .find_map(|text| Some(line.captures(text.trim_end())?["version"].to_string()))
    }
}

const fn version_check(args: &'static [&'static str], line: &'static str) -> VersionSource {
    version_check_with(args, &[], line)
}

const fn version_check_with(
    args: &'static [&'static str],
    env: &'static [(&'static str, &'static str)],
    line: &'static str,
) -> VersionSource {
    VersionSource::Command(VersionCheck { args, env, line })
}

const fn tool(
    id: &'static str,
    name: &'static str,
    commands: &'static [&'static str],
    version: VersionSource,
) -> KnownTool {
    KnownTool {
        id,
        name,
        commands,
        version,
    }
}

const VERSION: &[&str] = &["--version"];

pub const KNOWN_TOOLS: &[KnownTool] = &[
    tool(
        "rust",
        "Rust",
        &["rustc", "cargo", "rustup"],
        VersionSource::RustToolchains(VersionCheck {
            args: VERSION,
            // Rust itself ignores both; a rustup proxy that was not recognised stops at them.
            env: &[NO_AUTO_INSTALL, NO_TOOLCHAIN],
            line: r"^(?:rustc|cargo) {v}(?: \(|$)",
        }),
    ),
    tool("dotnet", ".NET SDK", &["dotnet"], VersionSource::DotnetSdks),
    tool("bun", "Bun", &["bun"], version_check(VERSION, "^{v}$")),
    tool(
        "deno",
        "Deno",
        &["deno"],
        version_check(VERSION, "^deno {v} "),
    ),
    tool("zig", "Zig", &["zig"], version_check(&["version"], "^{v}$")),
    tool(
        "php",
        "PHP",
        &["php"],
        version_check(VERSION, r"^PHP {v} \("),
    ),
    tool(
        "ruby",
        "Ruby",
        &["ruby"],
        version_check(VERSION, r"^ruby {v} \("),
    ),
    tool(
        "perl",
        "Perl",
        &["perl"],
        version_check(VERSION, r"^This is perl 5, .*\(v{v}\)"),
    ),
    // pnpm downloads and runs the version a project's `packageManager` names, unless told not to.
    tool(
        "pnpm",
        "pnpm",
        &["pnpm"],
        version_check_with(
            VERSION,
            &[
                ("pnpm_config_pm_on_fail", "ignore"),
                // The same setting in pnpm 10.
                ("npm_config_manage_package_manager_versions", "false"),
            ],
            "^{v}$",
        ),
    ),
    tool("yarn", "Yarn", &["yarn"], version_check(VERSION, "^{v}$")),
    tool(
        "uv",
        "uv",
        &["uv"],
        version_check(VERSION, r"^uv {v}(?: \(|$)"),
    ),
    tool(
        "maven",
        "Maven",
        &["mvn"],
        version_check(VERSION, r"^Apache Maven {v}(?: \(|$)"),
    ),
    tool(
        "gradle",
        "Gradle",
        &["gradle"],
        version_check(VERSION, "^Gradle {v}$"),
    ),
    tool(
        "cmake",
        "CMake",
        &["cmake"],
        version_check(VERSION, "^cmake version {v}$"),
    ),
    tool(
        "ninja",
        "Ninja",
        &["ninja"],
        version_check(VERSION, "^{v}$"),
    ),
    tool(
        "gcc",
        "GCC",
        &["gcc"],
        version_check(VERSION, r"^\S*gcc\S* \(.*\) {v}(?: |$)"),
    ),
    tool(
        "clang",
        "Clang",
        &["clang"],
        version_check(VERSION, r"^(?:.* )?clang version {v}(?: |$)"),
    ),
    tool(
        "docker",
        "Docker CLI",
        &["docker"],
        version_check(VERSION, "^Docker version {v},"),
    ),
    // Without `--client` it also asks the cluster.
    tool(
        "kubectl",
        "kubectl",
        &["kubectl"],
        version_check(
            &["version", "--client"],
            r#"^Client Version: (?:version\.Info\{.*GitVersion:")?v{v}(?:"|$)"#,
        ),
    ),
    tool(
        "gh",
        "GitHub CLI",
        &["gh"],
        version_check_with(
            VERSION,
            &[("GH_TELEMETRY", "false"), ("GH_NO_UPDATE_NOTIFIER", "1")],
            r"^gh version {v} \(",
        ),
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn read(id: &str, output: &str) -> Option<String> {
        let tool = KNOWN_TOOLS.iter().find(|t| t.id == id).unwrap();
        check(tool).unwrap().read(output)
    }

    fn check(tool: &KnownTool) -> Option<VersionCheck> {
        match tool.version {
            VersionSource::Command(check) | VersionSource::RustToolchains(check) => Some(check),
            VersionSource::DotnetSdks => None,
        }
    }

    /// Captured from the programs on the survey machine, 2026-12-22.
    #[test]
    fn versions_are_read_from_captured_output() {
        for (id, output, version) in [
            (
                "deno",
                "deno 2.9.9 (stable, release, x86_64-pc-windows-msvc)\r\nv8 15.8.62.23-rusty\r\ntypescript 6.0.3\r\n",
                "2.9.9",
            ),
            (
                "rust",
                "rustc 1.99.1 (58cf8f9c3 2026-10-13)\r\n",
                "1.99.1",
            ),
            ("pnpm", "12.30.1\n", "12.30.1"),
            ("docker", "Docker version 29.10.2, build 57d3ebd\n", "29.10.2"),
            (
                "kubectl",
                "Client Version: v1.36.1\nKustomize Version: v5.8.1\n",
                "1.36.1",
            ),
            (
                "gh",
                "gh version 2.108.0 (2026-12-16)\nhttps://github.com/cli/cli/releases/tag/v2.108.0\n",
                "2.108.0",
            ),
            (
                "perl",
                "\nThis is perl 5, version 44, subversion 0 (v5.44.0) built for x86_64-cygwin-thread-multi\n\nCopyright 1987-2026, Larry Wall\n",
                "5.44.0",
            ),
        ] {
            assert_eq!(read(id, output).as_deref(), Some(version), "{id}");
        }
    }

    /// Tools the survey machine does not have: the form comes from the project's own documentation
    /// or the source that prints it, read 2026-12-22.
    #[test]
    fn versions_are_read_from_documented_output() {
        for (id, output, version) in [
            // bun.sh/docs/installation: `bun --version` prints the bare version.
            ("bun", "1.3.1\n", "1.3.1"),
            // ziglang/zig 0.15.2 src/main.zig: `build_options.version ++ "\n"`.
            ("zig", "0.15.2\n", "0.15.2"),
            ("zig", "0.16.0-dev.1+0d7dd8b8d\n", "0.16.0-dev.1+0d7dd8b8d"),
            // php.net/manual/en/features.commandline.options.php
            (
                "php",
                "PHP 5.3.1 (cli) (built: Dec 11 2009 19:55:07) \nCopyright (c) 1997-2009 The PHP Group\n",
                "5.3.1",
            ),
            // ruby/ruby version.c: "ruby " RUBY_VERSION RUBY_PATCHLEVEL_STR " (" date …
            (
                "ruby",
                "ruby 3.4.1 (2024-12-25 revision 48d4efcb85) +PRISM [x64-mingw-ucrt]\n",
                "3.4.1",
            ),
            // yarnpkg/yarn src/cli/index.js: `console.log(version.trim())`.
            ("yarn", "1.22.22\n", "1.22.22"),
            // astral-sh/uv crates/uv-cli/src/version.rs and its tests.
            (
                "uv",
                "uv 0.9.5 (53b0f5d92 2023-10-19 x86_64-pc-windows-msvc)\n",
                "0.9.5",
            ),
            // maven.apache.org/install.html
            (
                "maven",
                "Apache Maven 3.10.3 (4234abdc589185140e07bdddc1df8641e20288df)\nMaven home: C:\\maven\n",
                "3.10.3",
            ),
            // kubectl before 1.28, kubernetes/kubernetes v1.27.0 kubectl/pkg/cmd/version/version.go:
            // "Client Version: %#v\n" of version.Info.
            (
                "kubectl",
                "Client Version: version.Info{Major:\"1\", Minor:\"27\", GitVersion:\"v1.27.0\", GitCommit:\"1b4df30b3cdfeaba6024e81e559a6cd09a089d65\", GitTreeState:\"clean\", GoVersion:\"go1.20.3\"}\nKustomize Version: v5.0.1\n",
                "1.27.0",
            ),
            // gradle/gradle v9.0.0 userguide/reference/installation.adoc
            (
                "gradle",
                "\n------------------------------------------------------------\nGradle 9.0.0\n------------------------------------------------------------\n\nKotlin:        2.2.0\n",
                "9.0.0",
            ),
            // Kitware/CMake Source/cmDocumentation.cxx: name " version " version.
            (
                "cmake",
                "cmake version 4.2.0\n\nCMake suite maintained and supported by Kitware (kitware.com/cmake).\n",
                "4.2.0",
            ),
            // ninja-build/ninja v1.13.1 src/version.cc
            ("ninja", "1.13.1\n", "1.13.1"),
            // gcc-mirror/gcc gcc/gcc.cc: "%s %s%s\n" of program, "(package) " and version.
            (
                "gcc",
                "gcc.exe (Rev8, Built by MSYS2 project) 15.2.0\nCopyright (C) 2025 Free Software Foundation, Inc.\n",
                "15.2.0",
            ),
            // llvm/llvm-project clang/lib/Basic/Version.cpp: vendor "clang version " version " (repo)".
            (
                "clang",
                "clang version 21.1.0 (https://github.com/llvm/llvm-project 3623fe661ae3)\nTarget: x86_64-pc-windows-msvc\n",
                "21.1.0",
            ),
            ("clang", "clang version 21.1.0\n", "21.1.0"),
        ] {
            assert_eq!(read(id, output).as_deref(), Some(version), "{id}: {output}");
        }
    }

    #[test]
    fn anything_else_is_not_guessed_at() {
        for tool in KNOWN_TOOLS {
            let Some(check) = check(tool) else { continue };
            for output in [
                "",
                "\n",
                "error: not found",
                "version unknown",
                "error 404.1 from proxy",
                "Listening on 127.0.0.1:8080",
            ] {
                assert_eq!(check.read(output), None, "{}: {output:?}", tool.id);
            }
        }
        assert_eq!(read("docker", "Podman version 5.1.0, build 1"), None);
    }
}
