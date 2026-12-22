//! Asks each known tool on PATH for its version, without letting it download, open a window, read a
//! project's files or hang.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use serde::Serialize;

use crate::env_store::EnvBackend;
use crate::error::WhichcraftError;
use crate::whichcraft::application::known_tools::{find_known_tools, without_verbatim_prefix};
use crate::whichcraft::application::rust_toolchains::read_rust;
use crate::whichcraft::domain::dotnet_sdk::{parse_sdk_list, DotnetSdk};
use crate::whichcraft::domain::known_tool::{
    VersionCheck, VersionSource, KNOWN_TOOLS, QUIET_SHIMS,
};
use crate::whichcraft::ports::machine::Machine;
use crate::whichcraft::ports::process::{ProcessRunner, ProcessSpec};

const TIME_LIMIT: Duration = Duration::from_secs(5);
const AT_ONCE: usize = 4;

/// Held while versions are read, so overlapping rescans together stay within `AT_ONCE`.
static READING: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum NotReadReason {
    /// A script or another file that is not an `.exe`.
    NotExe,
    /// An app execution alias or a Store app, which may open the Store.
    WindowsApps,
    /// A launcher that downloads the version it is set to, with no way to stop it.
    Downloads,
    /// Only .NET runtimes are installed.
    NoSdk,
    /// rustup has no default toolchain, or no toolchain at all.
    NoDefaultToolchain,
    /// `RUSTUP_TOOLCHAIN` names a toolchain that is not among the installed ones.
    ToolchainMissing,
    /// This rustup cannot be asked safely, so its default is not known.
    DefaultUnknown,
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
    /// What a new process gets outside any project.
    pub version: VersionRead,
    pub details: Option<VersionDetails>,
}

/// The versions behind a command that picks between several.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum VersionDetails {
    /// Newest first.
    DotnetSdks { sdks: Vec<DotnetSdk> },
    RustToolchains {
        toolchains: Vec<RustToolchain>,
        /// The value of `RUSTUP_TOOLCHAIN`, when it means something else than the default runs.
        overridden_by: Option<String>,
    },
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RustToolchain {
    pub name: String,
    pub path: String,
    pub version: VersionRead,
    pub default: bool,
}

pub fn read_known_tool_versions<B: EnvBackend>(
    backend: &B,
    machine: &dyn Machine,
    processes: &dyn ProcessRunner,
) -> Result<Vec<CopyVersion>, WhichcraftError> {
    let _one_scan = READING.lock().unwrap_or_else(|e| e.into_inner());
    let found = find_known_tools(backend, machine)?;
    let copies: Vec<(VersionSource, &str)> = found
        .iter()
        .filter_map(|row| Some((KNOWN_TOOLS.iter().find(|tool| tool.id == row.id)?, row)))
        .flat_map(|(tool, row)| {
            std::iter::once(&row.effective)
                .chain(&row.shadowed)
                .map(|copy| (tool.version, copy.path.as_str()))
        })
        .collect();
    let scan = Scan {
        machine,
        processes,
        env: processes.fresh_environment()?,
        // Without the folder nothing is run, but the rows that would not run anyway keep their
        // reason.
        folder: processes.empty_folder().ok(),
    };

    let next = AtomicUsize::new(0);
    let read: Vec<OnceLock<CopyVersion>> = copies.iter().map(|_| OnceLock::new()).collect();
    std::thread::scope(|scope| {
        for _ in 0..AT_ONCE.min(copies.len()) {
            scope.spawn(|| loop {
                let index = next.fetch_add(1, Ordering::Relaxed);
                let Some((source, path)) = copies.get(index) else {
                    break;
                };
                let (version, details) = scan.read(*source, path);
                let _ = read[index].set(CopyVersion {
                    path: path.to_string(),
                    version,
                    details,
                });
            });
        }
    });
    Ok(read
        .into_iter()
        .map(|version| {
            version
                .into_inner()
                .expect("every copy was given to a thread")
        })
        .collect())
}

/// What every program started in one scan shares.
pub(super) struct Scan<'a> {
    pub(super) machine: &'a dyn Machine,
    processes: &'a dyn ProcessRunner,
    env: HashMap<String, String>,
    folder: Option<PathBuf>,
}

impl Scan<'_> {
    fn read(&self, source: VersionSource, path: &str) -> (VersionRead, Option<VersionDetails>) {
        match source {
            VersionSource::Command(check) => (self.check(check, path), None),
            VersionSource::RustToolchains(check) => read_rust(self, check, path),
            VersionSource::DotnetSdks => self.read_dotnet(path),
        }
    }

    fn read_dotnet(&self, path: &str) -> (VersionRead, Option<VersionDetails>) {
        let sdks = match self.ask(path, &["--list-sdks"], &[]) {
            Ok(output) => parse_sdk_list(&output).ok_or(NotReadReason::Failed),
            Err(reason) => Err(reason),
        };
        match sdks {
            Ok(sdks) => match sdks.first() {
                Some(newest) => (
                    VersionRead::Read {
                        version: newest.version.clone(),
                    },
                    Some(VersionDetails::DotnetSdks { sdks }),
                ),
                None => (NotReadReason::NoSdk.into(), None),
            },
            Err(reason) => (reason.into(), None),
        }
    }

    pub(super) fn check(&self, check: VersionCheck, program: &str) -> VersionRead {
        match self.ask(program, check.args, check.env) {
            Ok(output) => match check.read(&output) {
                Some(version) => VersionRead::Read { version },
                None => NotReadReason::Failed.into(),
            },
            Err(reason) => reason.into(),
        }
    }

    /// What `program` prints, or why it was not run or gave nothing usable.
    pub(super) fn ask(
        &self,
        program: &str,
        args: &[&str],
        variables: &[(&str, &str)],
    ) -> Result<String, NotReadReason> {
        if let Some(reason) = self.refusal(program) {
            return Err(reason);
        }
        let folder = self.folder.as_ref().ok_or(NotReadReason::Failed)?;
        let mut env = self.env.clone();
        for (name, value) in QUIET_SHIMS.iter().chain(variables) {
            env.retain(|set, _| !set.eq_ignore_ascii_case(name));
            env.insert(name.to_string(), value.to_string());
        }
        let spec = ProcessSpec {
            program: program.into(),
            args: args.iter().map(|arg| arg.to_string()).collect(),
            env,
            cwd: folder.clone(),
        };
        self.processes
            .output_within(&spec, TIME_LIMIT)
            .map_err(|_| NotReadReason::Failed)
    }

    /// A variable a new process gets; an empty one counts as not set.
    pub(super) fn variable(&self, name: &str) -> Option<&str> {
        self.env
            .iter()
            .find(|(set, _)| set.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
            .filter(|value| !value.is_empty())
    }

    /// The file itself and, for a link, the file it leads to.
    pub(super) fn files(&self, path: &str) -> Vec<PathBuf> {
        let target = self
            .machine
            .resolve_path(Path::new(path))
            .map(|real| PathBuf::from(without_verbatim_prefix(&real.to_string_lossy())));
        std::iter::once(PathBuf::from(path)).chain(target).collect()
    }

    /// Why this file must not be run, judged by its own path and, for a link, by where it leads.
    fn refusal(&self, program: &str) -> Option<NotReadReason> {
        let files = self.files(program);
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
        } else if any(&|file| self.machine.is_file(&file.with_file_name("volta-shim.exe"))) {
            // Volta's launchers are copies of this file and fetch what they are set to run.
            Some(NotReadReason::Downloads)
        } else if any(&|file| !file.is_absolute()) {
            // A relative PATH entry means another file once the folder changes.
            Some(NotReadReason::Failed)
        } else {
            None
        }
    }
}

impl From<NotReadReason> for VersionRead {
    fn from(reason: NotReadReason) -> Self {
        VersionRead::NotRead { reason }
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
    fn scripts_and_store_apps_are_never_run() {
        let machine = machine(&[
            r"C:\s\mvn.cmd",
            r"C:\s\gradle.bat",
            r"C:\Users\me\AppData\Local\Microsoft\windowsapps\php.exe",
        ]);
        machine.add_file_link(
            r"C:\s\deno.exe",
            r"C:\Program Files\WindowsApps\Deno\deno.exe",
        );
        machine.add_file_link(r"C:\s\yarn.exe", r"C:\node\yarn.cmd");
        let processes = Arc::new(FakeProcessRunner::default());
        let result: HashMap<_, _> = versions(
            r"C:\s;C:\Users\me\AppData\Local\Microsoft\windowsapps",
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
        ] {
            assert_eq!(result.get(path), Some(&not_read(reason)), "{path}");
        }
        assert!(processes.asked.lock().unwrap().is_empty());
    }

    fn dotnet(reply: Option<&str>) -> CopyVersion {
        let machine = machine(&[r"C:\dotnet\dotnet.exe"]);
        let processes = Arc::new(FakeProcessRunner::default());
        if let Some(reply) = reply {
            processes.reply(r"C:\dotnet\dotnet.exe --list-sdks", reply);
        }
        let env = MemBackend::new().with_user([("Path", r"C:\dotnet")]);
        read_known_tool_versions(&env, &machine, &processes)
            .unwrap()
            .remove(0)
    }

    #[test]
    fn dotnet_shows_its_newest_sdk_and_lists_them_all() {
        let copy = dotnet(Some(
            "9.0.308 [C:\\dotnet\\sdk]\n10.0.100-rc.2 [C:\\dotnet\\sdk]\n",
        ));
        assert_eq!(copy.version, read("10.0.100-rc.2"));
        let Some(VersionDetails::DotnetSdks { sdks }) = copy.details else {
            panic!("{:?}", copy.details)
        };
        let versions: Vec<_> = sdks.iter().map(|sdk| sdk.version.as_str()).collect();
        assert_eq!(versions, ["10.0.100-rc.2", "9.0.308"]);
    }

    #[test]
    fn dotnet_with_only_runtimes_has_no_sdk_which_is_not_a_failure() {
        assert_eq!(dotnet(Some("")).version, not_read(NotReadReason::NoSdk));
        assert_eq!(dotnet(None).version, not_read(NotReadReason::Failed));
        assert_eq!(
            dotnet(Some("oops\n")).version,
            not_read(NotReadReason::Failed)
        );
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
