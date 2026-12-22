//! What manages each copy `find_known_tools` lists. Only reads files and the registry.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::env_store::EnvBackend;
use crate::error::WhichcraftError;
use crate::whichcraft::application::known_tools::{find_known_tools, real_file, variable};
use crate::whichcraft::application::rust_toolchains::{find_rustup, Rustup};
use crate::whichcraft::domain::known_tool::{VersionSource, KNOWN_TOOLS};
use crate::whichcraft::domain::managed_by::{covers, ManagedBy, ManagerFolders};
use crate::whichcraft::ports::installer_catalog::InstallerCatalog;
use crate::whichcraft::ports::machine::Machine;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CopyManager {
    pub path: String,
    /// `None` when nothing on this computer tells.
    pub manager: Option<ManagedBy>,
}

/// `env` is what a new process gets, and `stores` every install store Whichcraft has used.
pub fn find_known_tool_managers<B: EnvBackend>(
    backend: &B,
    machine: &dyn Machine,
    env: &HashMap<String, String>,
    catalog: &dyn InstallerCatalog,
    stores: Vec<PathBuf>,
) -> Result<Vec<CopyManager>, WhichcraftError> {
    let folders = manager_folders(env, catalog, stores);
    let mut managers = Vec::new();
    for row in find_known_tools(backend, machine)? {
        // Cargo puts what it installs beside rustup's proxies, so only Rust itself is rustup's.
        let is_rust = KNOWN_TOOLS.iter().any(|tool| {
            tool.id == row.id && matches!(tool.version, VersionSource::RustToolchains(_))
        });
        for copy in std::iter::once(&row.effective).chain(&row.shadowed) {
            let rustup_proxy =
                is_rust && !matches!(find_rustup(machine, env, &copy.path), Rustup::NotUsed);
            managers.push(CopyManager {
                manager: folders.manager_of(
                    Path::new(&copy.path),
                    &real_file(machine, copy),
                    rustup_proxy,
                ),
                path: copy.path.clone(),
            });
        }
    }
    Ok(managers)
}

fn manager_folders(
    env: &HashMap<String, String>,
    catalog: &dyn InstallerCatalog,
    stores: Vec<PathBuf>,
) -> ManagerFolders {
    let folder = |name: &str| variable(env, name).map(PathBuf::from);
    let inside = |name: &str, child: &str| folder(name).map(|parent| parent.join(child));
    // An entry that names a folder many programs share says nothing about the files in it.
    let shared: Vec<PathBuf> = [
        "ProgramFiles",
        "ProgramFiles(x86)",
        "ProgramData",
        "SystemRoot",
        "USERPROFILE",
        "APPDATA",
        "LOCALAPPDATA",
    ]
    .into_iter()
    .filter_map(folder)
    .chain(inside("LOCALAPPDATA", "Programs"))
    .collect();
    let mut programs = catalog.programs();
    programs.retain(|program| !shared.iter().any(|folder| covers(&program.root, folder)));
    ManagerFolders {
        whichcraft_stores: stores,
        scoop: [
            inside("USERPROFILE", "scoop"),
            inside("ProgramData", "scoop"),
            folder("SCOOP"),
            folder("SCOOP_GLOBAL"),
        ]
        .into_iter()
        .flatten()
        .collect(),
        chocolatey: folder("ChocolateyInstall")
            .or_else(|| inside("ProgramData", "chocolatey"))
            .into_iter()
            .collect(),
        programs,
        dotnet: catalog.dotnet_roots(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::env_store::MemBackend;
    use crate::whichcraft::domain::managed_by::InstalledProgram;
    use crate::whichcraft::fake::{FakeInstallerCatalog, FakeMachine};

    struct Computer {
        machine: FakeMachine,
        env: HashMap<String, String>,
        catalog: FakeInstallerCatalog,
    }

    impl Computer {
        fn new(files: &[&str]) -> Self {
            let machine = FakeMachine::default();
            machine.set_var("PATHEXT", ".COM;.EXE;.BAT;.CMD");
            for file in files {
                machine.add_file(file);
            }
            let env = [
                ("USERPROFILE", r"C:\Users\me"),
                ("ProgramData", r"C:\ProgramData"),
                ("ProgramFiles", r"C:\Program Files"),
            ];
            Self {
                machine,
                env: env.map(|(k, v)| (k.into(), v.into())).into(),
                catalog: FakeInstallerCatalog::default(),
            }
        }

        fn variable(mut self, name: &str, value: &str) -> Self {
            self.env.insert(name.into(), value.into());
            self
        }

        fn program(mut self, root: &str, name: &str, from_winget: bool) -> Self {
            self.catalog.programs.push(InstalledProgram {
                root: root.into(),
                name: name.into(),
                from_winget,
            });
            self
        }

        fn managers(&self, path: &'static str) -> Vec<Option<ManagedBy>> {
            let env = MemBackend::new().with_user([("Path", path)]);
            let stores = vec![r"D:\store".into(), r"E:\old-store".into()];
            find_known_tool_managers(&env, &self.machine, &self.env, &self.catalog, stores)
                .unwrap()
                .into_iter()
                .map(|copy| copy.manager)
                .collect()
        }
    }

    #[test]
    fn every_copy_has_its_own_manager() {
        let computer = Computer::new(&[
            r"C:\Program Files\Docker\Docker\resources\bin\kubectl.exe",
            r"C:\Users\me\scoop\shims\kubectl.exe",
            r"E:\old-store\k\kubectl.exe",
            r"C:\mine\kubectl.exe",
        ])
        .program(r"C:\Program Files\Docker\Docker", "Docker Desktop", false);
        assert_eq!(
            computer.managers(
                r"C:\Program Files\Docker\Docker\resources\bin;C:\Users\me\scoop\shims;E:\old-store\k;C:\mine"
            ),
            [
                Some(ManagedBy::Program {
                    name: "Docker Desktop".into()
                }),
                Some(ManagedBy::Scoop),
                Some(ManagedBy::Whichcraft),
                None,
            ]
        );
    }

    #[test]
    fn a_winget_link_is_judged_by_the_package_it_leads_to() {
        let computer = Computer::new(&[]).program(r"E:\moved\DenoLand.Deno_x", "Deno", true);
        computer
            .machine
            .add_file_link(r"C:\Links\deno.exe", r"E:\moved\DenoLand.Deno_x\deno.exe");
        assert_eq!(computer.managers(r"C:\Links"), [Some(ManagedBy::Winget)]);
    }

    #[test]
    fn rustups_proxies_are_rustups_but_what_cargo_installed_is_not() {
        let bin = r"C:\Users\me\.cargo\bin";
        let computer = Computer::new(&[
            &format!(r"{bin}\rustup.exe"),
            &format!(r"{bin}\rustc.exe"),
            &format!(r"{bin}\deno.exe"),
        ]);
        assert_eq!(
            computer.managers(r"C:\Users\me\.cargo\bin"),
            [Some(ManagedBy::Rustup), None]
        );
    }

    #[test]
    fn a_shim_of_a_rustup_proxy_is_rustups() {
        let proxy = r"C:\Users\me\.cargo\bin\rustc.exe";
        let shims = r"C:\Users\me\scoop\shims";
        let computer = Computer::new(&[
            proxy,
            r"C:\Users\me\.cargo\bin\rustup.exe",
            &format!(r"{shims}\rustc.exe"),
        ]);
        computer.machine.add_text_file(
            &format!(r"{shims}\rustc.shim"),
            &format!("path = \"{proxy}\""),
        );
        assert_eq!(
            computer.managers(r"C:\Users\me\scoop\shims"),
            [Some(ManagedBy::Rustup)]
        );
    }

    #[test]
    fn folders_the_user_chose_for_scoop_and_chocolatey_count() {
        let computer = Computer::new(&[
            r"D:\scoop\shims\deno.exe",
            r"D:\global\shims\bun.exe",
            r"D:\choco\bin\ninja.exe",
        ])
        .variable("SCOOP", r"D:\scoop")
        .variable("SCOOP_GLOBAL", r"D:\global")
        .variable("ChocolateyInstall", r"D:\choco");
        assert_eq!(
            computer.managers(r"D:\scoop\shims;D:\global\shims;D:\choco\bin"),
            [
                Some(ManagedBy::Scoop),
                Some(ManagedBy::Scoop),
                Some(ManagedBy::Chocolatey)
            ]
        );
        let usual = Computer::new(&[
            r"C:\ProgramData\scoop\shims\deno.exe",
            r"C:\ProgramData\chocolatey\bin\ninja.exe",
        ]);
        assert_eq!(
            usual.managers(r"C:\ProgramData\scoop\shims;C:\ProgramData\chocolatey\bin"),
            [Some(ManagedBy::Scoop), Some(ManagedBy::Chocolatey)]
        );
    }

    #[test]
    fn dotnet_is_known_by_the_folder_its_installer_registered() {
        let mut computer = Computer::new(&[r"C:\Program Files\dotnet\dotnet.exe"]);
        assert_eq!(computer.managers(r"C:\Program Files\dotnet"), [None]);
        computer.catalog.dotnet_roots = vec![r"C:\Program Files\dotnet\".into()];
        assert_eq!(
            computer.managers(r"C:\Program Files\dotnet"),
            [Some(ManagedBy::DotnetInstaller)]
        );
    }

    #[test]
    fn an_entry_that_names_a_shared_folder_claims_nothing() {
        let computer = Computer::new(&[r"C:\Program Files\GitHub CLI\gh.exe"])
            .program(r"C:\Program Files", "Careless", false)
            .program(r"C:\", "Very careless", false);
        assert_eq!(computer.managers(r"C:\Program Files\GitHub CLI"), [None]);
    }

    /// Reads this machine (no writes).
    /// `cargo test contract_known_tool_managers -- --ignored --nocapture`
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn contract_known_tool_managers_on_this_machine() {
        use crate::whichcraft::adapters::local::LocalMachine;
        use crate::whichcraft::adapters::win::installer_catalog::WinInstallerCatalogs;
        use crate::whichcraft::ports::installer_catalog::InstallerCatalogSource;
        let env = std::env::vars().collect();
        let start = std::time::Instant::now();
        let catalog = WinInstallerCatalogs.load().unwrap();
        println!("catalog read in {:?}", start.elapsed());
        let managers = find_known_tool_managers(
            &crate::env_backend::WinregBackend,
            &LocalMachine,
            &env,
            &*catalog,
            Vec::new(),
        )
        .unwrap();
        for copy in managers {
            println!("{} -> {:?}", copy.path, copy.manager);
        }
    }
}
