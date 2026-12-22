//! Which Rust runs behind rustup's commands. `rustc.exe` and `cargo.exe` in rustup's folder are
//! proxies that may install a toolchain when run, so only `rustup.exe` itself and the compilers
//! inside the toolchains are started.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::whichcraft::application::known_tool_versions::{
    NotReadReason, RustToolchain, Scan, VersionDetails, VersionRead,
};
use crate::whichcraft::application::known_tools::{
    files_behind, variable, without_verbatim_prefix,
};
use crate::whichcraft::domain::known_tool::VersionCheck;
use crate::whichcraft::domain::rustup::{
    obeys_no_auto_install, parse_toolchain_list, ListedToolchain, NO_AUTO_INSTALL, NO_TOOLCHAIN,
};
use crate::whichcraft::ports::machine::Machine;

/// Reads the Rust behind the command at `path`; `check` asks one compiler for its version.
pub(super) fn read_rust(
    scan: &Scan,
    check: VersionCheck,
    path: &str,
) -> (VersionRead, Option<VersionDetails>) {
    let rustup = match find_rustup(scan.machine, &scan.env, path) {
        Rustup::NotUsed => return (scan.check(check, path), None),
        Rustup::Missing => None,
        Rustup::At(rustup) => Some(rustup),
    };
    let requested = scan.variable("RUSTUP_TOOLCHAIN");
    let Some(listed) = rustup.and_then(|rustup| list_toolchains(scan, &rustup)) else {
        let toolchains = toolchains_on_disk(scan)
            .into_iter()
            .map(|toolchain| read_toolchain(scan, check, toolchain))
            .collect();
        return (
            NotReadReason::DefaultUnknown.into(),
            Some(VersionDetails::RustToolchains {
                toolchains,
                overridden_by: requested.map(String::from),
            }),
        );
    };

    // rustup also reports a toolchain as active because of a `rust-toolchain.toml` or an override
    // above the app's own folder, which says nothing about other folders. Only the variable does.
    let runs = listed.iter().position(|toolchain| match requested {
        Some(_) => toolchain.active,
        None => toolchain.default,
    });
    let overridden_by = requested
        .filter(|_| !runs.is_some_and(|runs| listed[runs].default))
        .map(String::from);
    let toolchains: Vec<RustToolchain> = listed
        .into_iter()
        .map(|toolchain| read_toolchain(scan, check, toolchain))
        .collect();
    let version = match (runs, requested) {
        (Some(runs), _) => toolchains[runs].version.clone(),
        // rustup takes a toolchain's folder too, and does not list it.
        (None, Some(folder)) if Path::new(folder).is_absolute() => {
            scan.check(check, &compiler(folder))
        }
        (None, Some(_)) => NotReadReason::ToolchainMissing.into(),
        (None, None) => NotReadReason::NoDefaultToolchain.into(),
    };
    (
        version,
        Some(VersionDetails::RustToolchains {
            toolchains,
            overridden_by,
        }),
    )
}

pub(super) enum Rustup {
    NotUsed,
    /// The command is in rustup's folder, but `rustup.exe` is not.
    Missing,
    At(String),
}

/// Older releases make the proxies copies or hard links instead of symbolic links, so what tells is
/// that `rustup.exe` lies next to the command, or that it is in Cargo's own folder.
pub(super) fn find_rustup(
    machine: &dyn Machine,
    env: &HashMap<String, String>,
    path: &str,
) -> Rustup {
    let files = files_behind(machine, path);
    if let Some(rustup) = files
        .iter()
        .map(|file| file.with_file_name("rustup.exe"))
        .find(|rustup| machine.is_file(rustup))
    {
        return Rustup::At(rustup.to_string_lossy().into_owned());
    }
    let cargo_bin = home(env, "CARGO_HOME", ".cargo").map(|cargo| cargo.join("bin"));
    let in_cargo_bin = cargo_bin.is_some_and(|bin| {
        files.iter().any(|file| {
            file.parent()
                .is_some_and(|folder| folder.as_os_str().eq_ignore_ascii_case(&bin))
        })
    });
    if in_cargo_bin {
        Rustup::Missing
    } else {
        Rustup::NotUsed
    }
}

fn home(env: &HashMap<String, String>, name: &str, default: &str) -> Option<PathBuf> {
    variable(env, name)
        .map(PathBuf::from)
        .or_else(|| Some(Path::new(variable(env, "USERPROFILE")?).join(default)))
}

/// The toolchains with the active and default one marked, or `None` when this rustup is too old to
/// be stopped from installing one, or its answer is not understood.
fn list_toolchains(scan: &Scan, rustup: &str) -> Option<Vec<ListedToolchain>> {
    let version = scan
        .ask(rustup, &["--version"], &[NO_AUTO_INSTALL, NO_TOOLCHAIN])
        .ok()?;
    if !obeys_no_auto_install(&version) {
        return None;
    }
    let list = scan
        .ask(rustup, &["toolchain", "list", "-v"], &[NO_AUTO_INSTALL])
        .ok()?;
    parse_toolchain_list(&list)
}

/// The names rustup's folder shows by itself.
fn toolchains_on_disk(scan: &Scan) -> Vec<ListedToolchain> {
    let Some(rustup_home) = home(&scan.env, "RUSTUP_HOME", ".rustup") else {
        return Vec::new();
    };
    let mut toolchains: Vec<ListedToolchain> = scan
        .machine
        .entries(&rustup_home.join("toolchains"))
        .into_iter()
        .filter(|folder| scan.machine.is_dir(folder))
        .filter_map(|folder| {
            Some(ListedToolchain {
                name: folder.file_name()?.to_string_lossy().into_owned(),
                path: folder.to_string_lossy().into_owned(),
                active: false,
                default: false,
            })
        })
        .collect();
    toolchains.sort_by(|a, b| a.name.cmp(&b.name));
    toolchains
}

fn compiler(toolchain: &str) -> String {
    let file = Path::new(toolchain).join("bin").join("rustc.exe");
    file.to_string_lossy().into_owned()
}

fn read_toolchain(scan: &Scan, check: VersionCheck, toolchain: ListedToolchain) -> RustToolchain {
    let path = without_verbatim_prefix(&toolchain.path);
    RustToolchain {
        version: scan.check(check, &compiler(&path)),
        name: toolchain.name,
        path,
        default: toolchain.default,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::env_store::MemBackend;
    use crate::whichcraft::application::known_tool_versions::{
        read_known_tool_versions, CopyVersion,
    };
    use crate::whichcraft::fake::{FakeMachine, FakeProcessRunner};
    use std::sync::Arc;

    const BIN: &str = r"C:\Users\me\.cargo\bin";
    const RUSTUP: &str = r"C:\Users\me\.cargo\bin\rustup.exe";

    struct Rust {
        machine: FakeMachine,
        processes: FakeProcessRunner,
    }

    /// rustup with links as proxies, as it installs itself today.
    fn rustup(version: &str, list: &str) -> Rust {
        let machine = FakeMachine::default();
        machine.set_var("PATHEXT", ".COM;.EXE;.BAT;.CMD");
        machine.add_file(RUSTUP);
        for proxy in ["rustc", "cargo"] {
            machine.add_file_link(&format!(r"{BIN}\{proxy}.exe"), RUSTUP);
        }
        let processes = FakeProcessRunner {
            environment: HashMap::from([("USERPROFILE".into(), r"C:\Users\me".into())]),
            ..Default::default()
        };
        processes.reply(&format!("{RUSTUP} --version"), version);
        processes.reply(&format!("{RUSTUP} toolchain list -v"), list);
        Rust { machine, processes }
    }

    const NEW: &str = "rustup 1.29.4 (373310ae7 2026-12-15)\n";

    impl Rust {
        fn toolchain(self, folder: &str, version: &str) -> Self {
            let compiler = format!(r"{folder}\bin\rustc.exe");
            self.machine.add_file(&compiler);
            self.processes.reply(
                &compiler,
                &format!("rustc {version} (58cf8f9c3 2026-10-13)\n"),
            );
            self
        }

        fn variable(mut self, name: &str, value: &str) -> Self {
            self.processes.environment.insert(name.into(), value.into());
            self
        }

        fn read(self, path: &'static str) -> (CopyVersion, Arc<FakeProcessRunner>) {
            let env = MemBackend::new().with_user([("Path", path)]);
            let processes = Arc::new(self.processes);
            let mut copies = read_known_tool_versions(&env, &self.machine, &processes).unwrap();
            for (spec, _) in processes.asked.lock().unwrap().iter() {
                let program = spec.program.to_ascii_lowercase();
                assert!(
                    !program.starts_with(&BIN.to_ascii_lowercase())
                        || program == RUSTUP.to_ascii_lowercase(),
                    "ran a proxy: {program}"
                );
                assert_eq!(spec.env["RUSTUP_AUTO_INSTALL"], "0", "{program}");
            }
            (copies.remove(0), processes)
        }
    }

    fn read(version: &str) -> VersionRead {
        VersionRead::Read {
            version: version.into(),
        }
    }

    fn toolchains(copy: &CopyVersion) -> Vec<(&str, VersionRead, bool)> {
        match &copy.details {
            Some(VersionDetails::RustToolchains { toolchains, .. }) => toolchains
                .iter()
                .map(|t| (t.name.as_str(), t.version.clone(), t.default))
                .collect(),
            other => panic!("{other:?}"),
        }
    }

    fn overridden_by(copy: &CopyVersion) -> Option<&str> {
        match &copy.details {
            Some(VersionDetails::RustToolchains { overridden_by, .. }) => overridden_by.as_deref(),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn the_default_toolchain_runs_and_the_others_are_listed() {
        let (copy, _) = rustup(
            NEW,
            "stable (active, default) C:\\r\\stable\n1.99.1 C:\\r\\old\n",
        )
        .toolchain(r"C:\r\stable", "1.100.1")
        .toolchain(r"C:\r\old", "1.99.1")
        .read(BIN);
        assert_eq!(copy.path, format!(r"{BIN}\rustc.exe"));
        assert_eq!(copy.version, read("1.100.1"));
        assert_eq!(
            toolchains(&copy),
            [
                ("stable", read("1.100.1"), true),
                ("1.99.1", read("1.99.1"), false),
            ]
        );
        assert_eq!(overridden_by(&copy), None);
    }

    #[test]
    fn rustup_toolchain_wins_over_the_default() {
        let (copy, _) = rustup(
            NEW,
            "stable (default) C:\\r\\stable\n1.99.1 (active) C:\\r\\old\n",
        )
        .toolchain(r"C:\r\stable", "1.100.1")
        .toolchain(r"C:\r\old", "1.99.1")
        .variable("Rustup_Toolchain", "1.99.1")
        .read(BIN);
        assert_eq!(copy.version, read("1.99.1"));
        assert_eq!(overridden_by(&copy), Some("1.99.1"));
    }

    #[test]
    fn rustup_toolchain_naming_the_default_overrides_nothing() {
        let (copy, _) = rustup(NEW, "stable (active, default) C:\\r\\stable\n")
            .toolchain(r"C:\r\stable", "1.100.1")
            .variable("RUSTUP_TOOLCHAIN", "stable")
            .read(BIN);
        assert_eq!(copy.version, read("1.100.1"));
        assert_eq!(overridden_by(&copy), None);
    }

    #[test]
    fn a_missing_rustup_toolchain_is_said_and_not_replaced_by_the_default() {
        let (copy, _) = rustup(NEW, "stable (default) C:\\r\\stable\n")
            .toolchain(r"C:\r\stable", "1.100.1")
            .variable("RUSTUP_TOOLCHAIN", "1.50.0")
            .read(BIN);
        assert_eq!(copy.version, NotReadReason::ToolchainMissing.into());
        assert_eq!(overridden_by(&copy), Some("1.50.0"));
        assert_eq!(toolchains(&copy).len(), 1);
    }

    #[test]
    fn an_override_above_the_apps_folder_does_not_count_as_what_runs() {
        let (copy, _) = rustup(
            NEW,
            "stable (default) C:\\r\\stable\n1.99.1 (active) C:\\r\\old\n",
        )
        .toolchain(r"C:\r\stable", "1.100.1")
        .toolchain(r"C:\r\old", "1.99.1")
        .read(BIN);
        assert_eq!(copy.version, read("1.100.1"));
        assert_eq!(overridden_by(&copy), None);
    }

    #[test]
    fn no_default_is_said() {
        for list in ["", "no installed toolchains\n", "1.99.1 C:\\r\\old\n"] {
            let (copy, _) = rustup(NEW, list).read(BIN);
            assert_eq!(
                copy.version,
                NotReadReason::NoDefaultToolchain.into(),
                "{list}"
            );
        }
    }

    #[test]
    fn asking_rustup_for_its_version_cannot_install_anything() {
        let (_, processes) = rustup(NEW, "")
            .variable("RUSTUP_TOOLCHAIN", "nightly")
            .read(BIN);
        let asked = processes.asked.lock().unwrap();
        assert_eq!(asked[0].0.args, ["--version"]);
        assert_eq!(
            asked[0].0.env["RUSTUP_TOOLCHAIN"],
            "whichcraft-version-check"
        );
        assert_eq!(asked[1].0.args, ["toolchain", "list", "-v"]);
        assert_eq!(asked[1].0.env["RUSTUP_TOOLCHAIN"], "nightly");
    }

    #[test]
    fn an_old_or_unknown_rustup_is_not_asked_for_its_list() {
        for version in ["rustup 1.27.1 (54dd3d00f 2024-04-24)\n", "something else\n"] {
            let (copy, processes) = rustup(version, "stable (default) C:\\r\\stable\n")
                .toolchain(r"C:\Users\me\.rustup\toolchains\stable", "1.100.1")
                .toolchain(r"C:\Users\me\.rustup\toolchains\1.99.1", "1.99.1")
                .read(BIN);
            assert_eq!(copy.version, NotReadReason::DefaultUnknown.into());
            assert_eq!(
                toolchains(&copy),
                [
                    ("1.99.1", read("1.99.1"), false),
                    ("stable", read("1.100.1"), false),
                ]
            );
            let asked = processes.asked.lock().unwrap();
            assert!(!asked.iter().any(|(s, _)| s.args.contains(&"list".into())));
        }
    }

    #[test]
    fn rustup_home_and_cargo_home_are_respected() {
        let (copy, _) = rustup("rustup 1.27.1 (54dd3d00f 2024-04-24)\n", "")
            .toolchain(r"D:\rustup\toolchains\nightly", "1.101.0-nightly")
            .variable("RUSTUP_HOME", r"D:\rustup")
            .read(BIN);
        assert_eq!(
            toolchains(&copy),
            [("nightly", read("1.101.0-nightly"), false)]
        );

        // Proxies whose rustup.exe is gone are still proxies.
        let rust = rustup(NEW, "").variable("CARGO_HOME", r"D:\cargo");
        rust.machine.add_file(r"D:\cargo\bin\cargo.exe");
        let (copy, processes) = rust.read(r"D:\cargo\bin");
        assert_eq!(copy.version, NotReadReason::DefaultUnknown.into());
        assert!(processes.asked.lock().unwrap().is_empty());
    }

    #[test]
    fn a_proxy_that_cannot_be_recognised_has_no_toolchain_to_install() {
        // An old Cargo folder without rustup.exe, left on PATH after CARGO_HOME moved.
        let rust = rustup(NEW, "").variable("CARGO_HOME", r"D:\cargo");
        rust.machine.add_file(r"E:\old\bin\rustc.exe");
        let (_, processes) = rust.read(r"E:\old\bin");
        assert_eq!(
            processes.asked.lock().unwrap()[0].0.env["RUSTUP_TOOLCHAIN"],
            "whichcraft-version-check"
        );
    }

    #[test]
    fn a_shim_of_a_proxy_is_not_run() {
        let rust = rustup(NEW, "stable (active, default) C:\\r\\stable\n")
            .toolchain(r"C:\r\stable", "1.100.1");
        rust.machine.add_file(r"C:\shims\rustc.exe");
        rust.machine.add_text_file(
            r"C:\shims\rustc.shim",
            &format!("path = \"{BIN}\\rustc.exe\""),
        );
        let (copy, processes) = rust.read(r"C:\shims");
        assert_eq!(copy.version, read("1.100.1"));
        let asked = processes.asked.lock().unwrap();
        assert!(!asked.iter().any(|(s, _)| s.program.contains("shims")));
    }

    #[test]
    fn a_leftover_shim_does_not_hide_that_a_link_is_a_proxy() {
        let rust = rustup(NEW, "stable (active, default) C:\\r\\stable\n")
            .toolchain(r"C:\r\stable", "1.100.1");
        rust.machine.add_file_link(r"D:\bin\rustc.exe", RUSTUP);
        rust.machine.add_file(r"C:\other\rustc.exe");
        rust.machine
            .add_text_file(r"D:\bin\rustc.shim", r#"path = "C:\other\rustc.exe""#);
        let (copy, _) = rust.read(r"D:\bin");
        assert_eq!(copy.version, read("1.100.1"));
    }

    #[test]
    fn rustup_toolchain_can_be_a_folder() {
        let (copy, _) = rustup(NEW, "stable (default) C:\\r\\stable\n")
            .toolchain(r"C:\r\stable", "1.100.1")
            .toolchain(r"D:\build\stage1", "1.101.0-dev")
            .variable("RUSTUP_TOOLCHAIN", r"D:\build\stage1")
            .read(BIN);
        assert_eq!(copy.version, read("1.101.0-dev"));
        assert_eq!(overridden_by(&copy), Some(r"D:\build\stage1"));
    }

    #[test]
    fn rustup_toolchain_is_named_even_when_the_default_is_unknown() {
        let (copy, _) = rustup("rustup 1.27.1 (54dd3d00f 2024-04-24)\n", "")
            .variable("RUSTUP_TOOLCHAIN", "1.99.1")
            .read(BIN);
        assert_eq!(copy.version, NotReadReason::DefaultUnknown.into());
        assert_eq!(overridden_by(&copy), Some("1.99.1"));
    }

    #[test]
    fn a_proxy_that_is_a_copy_of_rustup_is_not_run() {
        let rust = rustup(NEW, "stable (active, default) C:\\r\\stable\n")
            .toolchain(r"C:\r\stable", "1.100.1");
        rust.machine.add_file(r"D:\bin\rustc.exe");
        rust.machine.add_file(r"D:\bin\rustup.exe");
        let (_, processes) = rust.read(r"D:\bin");
        let asked = processes.asked.lock().unwrap();
        assert!(asked.iter().all(|(s, _)| s.program == r"D:\bin\rustup.exe"));
    }

    #[test]
    fn a_linked_toolchain_shows_and_one_without_a_compiler_does_not_hide_the_row() {
        let (copy, _) = rustup(
            NEW,
            "mine (active, default) \\\\?\\D:\\build\\stage1\nbroken C:\\r\\broken\n",
        )
        .toolchain(r"D:\build\stage1", "1.101.0-dev")
        .read(BIN);
        assert_eq!(copy.version, read("1.101.0-dev"));
        assert_eq!(
            toolchains(&copy)[1],
            ("broken", NotReadReason::Failed.into(), false)
        );
    }

    #[test]
    fn rust_without_rustup_is_asked_directly() {
        let rust = rustup(NEW, "");
        rust.machine
            .add_file(r"C:\Program Files\Rust\bin\rustc.exe");
        rust.processes.reply(
            r"C:\Program Files\Rust\bin\rustc.exe",
            "rustc 1.99.1 (58cf8f9c3 2026-10-13)\n",
        );
        let (copy, _) = rust.read(r"C:\Program Files\Rust\bin");
        assert_eq!(copy.version, read("1.99.1"));
        assert_eq!(copy.details, None);
    }
}
