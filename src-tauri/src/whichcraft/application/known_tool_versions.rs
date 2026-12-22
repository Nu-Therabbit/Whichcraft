//! Asks each known tool on PATH for its version, without letting it download, open a window, read a
//! project's files or hang.

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use serde::Serialize;

use crate::env_store::EnvBackend;
use crate::error::WhichcraftError;
use crate::whichcraft::application::known_tools::{find_known_tools, CommandCopy};
use crate::whichcraft::domain::known_tool::{VersionCheck, KNOWN_TOOLS};
use crate::whichcraft::ports::machine::Machine;
use crate::whichcraft::ports::process::{ProcessRunner, ProcessSpec};

const TIME_LIMIT: Duration = Duration::from_secs(5);
const AT_ONCE: usize = 4;

/// Held while versions are read, so overlapping rescans together stay within `AT_ONCE`.
static READING: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum NotReadReason {
    /// Whichcraft does not know a safe way to ask this tool.
    Unsupported,
    /// A script or another file that is not an `.exe`.
    NotExe,
    /// An app execution alias or a Store app, which may open the Store.
    WindowsApps,
    /// A launcher that downloads the version it is set to, with no way to stop it.
    Downloads,
    /// It was asked, and failed, took too long or answered something unexpected.
    Failed,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum VersionRead {
    Read { version: String },
    NotRead { reason: NotReadReason },
}

/// The version of the copy at `path`, which is how the UI finds the row it belongs to.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CopyVersion {
    pub path: String,
    pub version: VersionRead,
}

pub fn read_known_tool_versions<B: EnvBackend>(
    backend: &B,
    machine: &dyn Machine,
    processes: &dyn ProcessRunner,
) -> Result<Vec<CopyVersion>, WhichcraftError> {
    let _one_scan = READING.lock().unwrap_or_else(|e| e.into_inner());
    let found = find_known_tools(backend, machine)?;
    let copies: Vec<(Option<VersionCheck>, &CommandCopy)> = found
        .iter()
        .flat_map(|row| {
            let tool = KNOWN_TOOLS.iter().find(|tool| tool.id == row.id);
            std::iter::once(&row.effective)
                .chain(&row.shadowed)
                .map(move |copy| (tool.and_then(|tool| tool.version), copy))
        })
        .collect();
    let env = processes.fresh_environment()?;
    // Without the folder nothing is run, but the rows that would not run anyway keep their reason.
    let folder = processes.empty_folder().ok();

    let next = AtomicUsize::new(0);
    let read: Vec<OnceLock<VersionRead>> = copies.iter().map(|_| OnceLock::new()).collect();
    std::thread::scope(|scope| {
        for _ in 0..AT_ONCE.min(copies.len()) {
            scope.spawn(|| loop {
                let index = next.fetch_add(1, Ordering::Relaxed);
                let Some((check, copy)) = copies.get(index) else {
                    break;
                };
                let version =
                    read_version(*check, copy, machine, processes, &env, folder.as_deref());
                let _ = read[index].set(version);
            });
        }
    });
    Ok(copies
        .iter()
        .zip(read)
        .map(|((_, copy), version)| CopyVersion {
            path: copy.path.clone(),
            version: version
                .into_inner()
                .expect("every copy was given to a thread"),
        })
        .collect())
}

fn read_version(
    check: Option<VersionCheck>,
    copy: &CommandCopy,
    machine: &dyn Machine,
    processes: &dyn ProcessRunner,
    env: &HashMap<String, String>,
    folder: Option<&Path>,
) -> VersionRead {
    let Some(check) = check else {
        return VersionRead::NotRead {
            reason: NotReadReason::Unsupported,
        };
    };
    if let Some(reason) = refusal(copy, machine) {
        return VersionRead::NotRead { reason };
    }
    let Some(folder) = folder else {
        return VersionRead::NotRead {
            reason: NotReadReason::Failed,
        };
    };
    let mut env = env.clone();
    for (name, value) in check.variables() {
        env.retain(|set, _| !set.eq_ignore_ascii_case(name));
        env.insert(name.to_string(), value.to_string());
    }
    let spec = ProcessSpec {
        program: copy.path.clone(),
        args: check.args.iter().map(|arg| arg.to_string()).collect(),
        env,
        cwd: folder.to_path_buf(),
    };
    let output = processes.output_within(&spec, TIME_LIMIT).ok();
    match output.and_then(|output| check.read(&output)) {
        Some(version) => VersionRead::Read { version },
        None => VersionRead::NotRead {
            reason: NotReadReason::Failed,
        },
    }
}

/// Why this file must not be run, judged by its own path and, for a link, by where it leads.
fn refusal(copy: &CommandCopy, machine: &dyn Machine) -> Option<NotReadReason> {
    let files: Vec<&Path> = std::iter::once(&copy.path)
        .chain(&copy.target)
        .map(Path::new)
        .collect();
    let any = |test: &dyn Fn(&Path) -> bool| files.iter().any(|file| test(file));
    let is_exe = |file: &Path| {
        file.extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
    };
    if any(&|file| {
        file.components()
            .any(|part| part.as_os_str().eq_ignore_ascii_case("WindowsApps"))
    }) {
        Some(NotReadReason::WindowsApps)
    } else if any(&|file| !is_exe(file)) {
        Some(NotReadReason::NotExe)
    } else if any(&|file| machine.is_file(&file.with_file_name("volta-shim.exe"))) {
        // Volta's launchers are copies of this file and fetch what they are set to run.
        Some(NotReadReason::Downloads)
    } else if any(&|file| !file.is_absolute()) {
        // A relative PATH entry means another file once the folder changes.
        Some(NotReadReason::Failed)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::env_store::MemBackend;
    use crate::whichcraft::fake::{FakeMachine, FakeProcessRunner};
    use std::sync::Arc;

    fn machine(files: &[&str]) -> FakeMachine {
        let machine = FakeMachine::default();
        machine.set_var("PATHEXT", ".COM;.EXE;.BAT;.CMD");
        for file in files {
            machine.add_file(file);
        }
        machine
    }

    fn versions(
        path: &'static str,
        machine: &FakeMachine,
        processes: &Arc<FakeProcessRunner>,
    ) -> Vec<(String, VersionRead)> {
        let env = MemBackend::new().with_user([("Path", path)]);
        read_known_tool_versions(&env, machine, processes)
            .unwrap()
            .into_iter()
            .map(|copy| (copy.path, copy.version))
            .collect()
    }

    fn read(version: &str) -> VersionRead {
        VersionRead::Read {
            version: version.into(),
        }
    }

    fn not_read(reason: NotReadReason) -> VersionRead {
        VersionRead::NotRead { reason }
    }

    #[test]
    fn every_copy_is_asked_for_its_own_version() {
        let machine = machine(&[r"C:\one\gh.exe", r"C:\two\gh.exe"]);
        let processes = Arc::new(FakeProcessRunner::default());
        processes.reply(r"C:\one\gh.exe", "gh version 2.108.0 (2026-12-16)\n");
        processes.reply(r"C:\two\gh.exe", "gh version 2.60.1 (2024-10-25)\n");
        assert_eq!(
            versions(r"C:\one;C:\two", &machine, &processes),
            [
                (r"C:\one\gh.exe".into(), read("2.108.0")),
                (r"C:\two\gh.exe".into(), read("2.60.1")),
            ]
        );
    }

    #[test]
    fn a_tool_runs_in_the_empty_folder_with_the_fresh_environment_and_a_limit() {
        let machine = machine(&[r"C:\k\kubectl.exe"]);
        let processes = Arc::new(FakeProcessRunner {
            environment: HashMap::from([("Path".into(), r"C:\k".into())]),
            ..Default::default()
        });
        versions(r"C:\k", &machine, &processes);
        let asked = processes.asked.lock().unwrap();
        let (spec, limit) = &asked[0];
        assert_eq!(spec.program, r"C:\k\kubectl.exe");
        assert_eq!(spec.args, ["version", "--client"]);
        assert_eq!(spec.cwd, Path::new(r"C:\app\empty"));
        assert_eq!(*limit, Duration::from_secs(5));
        assert_eq!(
            spec.env,
            HashMap::from([
                ("Path".into(), r"C:\k".into()),
                ("MISE_AUTO_INSTALL".into(), "false".into()),
                ("AQUA_DISABLE_LAZY_INSTALL".into(), "true".into()),
            ])
        );
    }

    #[test]
    fn pnpm_may_not_switch_versions_whatever_the_user_set() {
        let machine = machine(&[r"C:\p\pnpm.exe"]);
        let processes = Arc::new(FakeProcessRunner {
            environment: HashMap::from([("PNPM_CONFIG_PM_ON_FAIL".into(), "download".into())]),
            ..Default::default()
        });
        versions(r"C:\p", &machine, &processes);
        let asked = processes.asked.lock().unwrap();
        // Windows ignores the case of names, so two spellings would leave it open which one wins.
        let set: Vec<_> = asked[0]
            .0
            .env
            .iter()
            .filter(|(name, _)| name.eq_ignore_ascii_case("pnpm_config_pm_on_fail"))
            .map(|(_, value)| value.as_str())
            .collect();
        assert_eq!(set, ["ignore"]);
        // pnpm 10 has another name for it.
        assert_eq!(
            asked[0].0.env["npm_config_manage_package_manager_versions"],
            "false"
        );
    }

    #[test]
    fn scripts_store_apps_and_unsupported_tools_are_never_run() {
        let machine = machine(&[
            r"C:\s\mvn.cmd",
            r"C:\s\gradle.bat",
            r"C:\cargo\rustc.exe",
            r"C:\dotnet\dotnet.exe",
            r"C:\Users\me\AppData\Local\Microsoft\windowsapps\php.exe",
        ]);
        machine.add_file_link(
            r"C:\s\deno.exe",
            r"C:\Program Files\WindowsApps\Deno\deno.exe",
        );
        machine.add_file_link(r"C:\s\yarn.exe", r"C:\node\yarn.cmd");
        let processes = Arc::new(FakeProcessRunner::default());
        let result: HashMap<_, _> = versions(
            r"C:\s;C:\cargo;C:\dotnet;C:\Users\me\AppData\Local\Microsoft\windowsapps",
            &machine,
            &processes,
        )
        .into_iter()
        .collect();
        for (path, reason) in [
            (r"C:\s\mvn.cmd", NotReadReason::NotExe),
            (r"C:\s\gradle.bat", NotReadReason::NotExe),
            (r"C:\s\yarn.exe", NotReadReason::NotExe),
            (r"C:\s\deno.exe", NotReadReason::WindowsApps),
            (
                r"C:\Users\me\AppData\Local\Microsoft\windowsapps\php.exe",
                NotReadReason::WindowsApps,
            ),
            (r"C:\cargo\rustc.exe", NotReadReason::Unsupported),
            (r"C:\dotnet\dotnet.exe", NotReadReason::Unsupported),
        ] {
            assert_eq!(result.get(path), Some(&not_read(reason)), "{path}");
        }
        assert!(processes.asked.lock().unwrap().is_empty());
    }

    #[test]
    fn a_volta_launcher_is_not_run_because_it_downloads() {
        let machine = machine(&[r"C:\Volta\yarn.exe", r"C:\Volta\volta-shim.exe"]);
        let processes = Arc::new(FakeProcessRunner::default());
        assert_eq!(
            versions(r"C:\Volta", &machine, &processes),
            [(
                r"C:\Volta\yarn.exe".into(),
                not_read(NotReadReason::Downloads)
            )]
        );
        assert!(processes.asked.lock().unwrap().is_empty());
    }

    #[test]
    fn a_tool_that_fails_or_answers_oddly_leaves_the_others_alone() {
        let machine = machine(&[r"C:\t\deno.exe", r"C:\t\docker.exe", r"C:\t\gh.exe"]);
        let processes = Arc::new(FakeProcessRunner::default());
        processes.reply(r"C:\t\docker.exe", "Docker version ?, build 57d3ebd\n");
        processes.reply(r"C:\t\gh.exe", "gh version 2.108.0 (2026-12-16)\n");
        assert_eq!(
            versions(r"C:\t", &machine, &processes),
            [
                (r"C:\t\deno.exe".into(), not_read(NotReadReason::Failed)),
                (r"C:\t\docker.exe".into(), not_read(NotReadReason::Failed)),
                (r"C:\t\gh.exe".into(), read("2.108.0")),
            ]
        );
    }

    #[test]
    fn without_an_empty_folder_nothing_runs_and_other_reasons_still_show() {
        let machine = machine(&[r"C:\t\mvn.cmd", r"C:\t\gh.exe"]);
        let processes = Arc::new(FakeProcessRunner {
            no_empty_folder: true,
            ..Default::default()
        });
        processes.reply(r"C:\t\gh.exe", "gh version 2.108.0 (2026-12-16)\n");
        assert_eq!(
            versions(r"C:\t", &machine, &processes),
            [
                (r"C:\t\mvn.cmd".into(), not_read(NotReadReason::NotExe)),
                (r"C:\t\gh.exe".into(), not_read(NotReadReason::Failed)),
            ]
        );
        assert!(processes.asked.lock().unwrap().is_empty());
    }

    #[test]
    fn at_most_four_run_at_once_even_when_two_scans_overlap() {
        let names = [
            "bun", "deno", "zig", "php", "ruby", "perl", "pnpm", "yarn", "uv",
        ];
        let files: Vec<String> = names.iter().map(|n| format!(r"C:\t\{n}.exe")).collect();
        let machine = machine(&files.iter().map(String::as_str).collect::<Vec<_>>());
        let processes = Arc::new(FakeProcessRunner {
            delay: Duration::from_millis(20),
            ..Default::default()
        });
        std::thread::scope(|scope| {
            scope.spawn(|| versions(r"C:\t", &machine, &processes));
            scope.spawn(|| versions(r"C:\t", &machine, &processes));
        });
        assert_eq!(processes.asked.lock().unwrap().len(), 18);
        assert_eq!(processes.running.lock().unwrap().1, 4);
    }

    /// Runs the tools on this machine. `cargo test contract_known_tool_versions -- --ignored --nocapture`
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn contract_known_tool_versions_on_this_machine() {
        use crate::whichcraft::adapters::{local::LocalMachine, win::process::WinProcessRunner};
        let started = std::time::Instant::now();
        let versions = read_known_tool_versions(
            &crate::env_backend::WinregBackend,
            &LocalMachine,
            &WinProcessRunner,
        )
        .unwrap();
        println!("{versions:#?}\n{:?}", started.elapsed());
        assert!(!versions.is_empty());
        for copy in versions {
            assert_ne!(
                copy.version,
                not_read(NotReadReason::Failed),
                "{}",
                copy.path
            );
        }
    }
}
