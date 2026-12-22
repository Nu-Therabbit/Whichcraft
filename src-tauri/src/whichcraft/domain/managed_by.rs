//! What installed a tool, and so what updates it. Decided from where its files are and what is
//! registered on this computer, never from the name of a file.

use std::path::{Path, PathBuf};

use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ManagedBy {
    Whichcraft,
    Rustup,
    Scoop,
    Chocolatey,
    Winget,
    DotnetInstaller,
    /// A program in Windows' list of installed apps.
    Program {
        name: String,
    },
}

/// An uninstall entry that says where its program is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledProgram {
    pub root: PathBuf,
    pub name: String,
    /// winget wrote the entry itself, as it does for portable packages. For other packages it runs
    /// their own installer, which leaves an ordinary entry.
    pub from_winget: bool,
}

/// What this computer says about who installs what, the same for every tool.
#[derive(Debug, Default)]
pub struct ManagerFolders {
    pub whichcraft_stores: Vec<PathBuf>,
    pub scoop: Vec<PathBuf>,
    pub chocolatey: Vec<PathBuf>,
    pub programs: Vec<InstalledProgram>,
    /// Where .NET's installer registered `dotnet.exe`.
    pub dotnet: Vec<PathBuf>,
}

impl ManagerFolders {
    /// What manages the command at `path`, whose real file is `real`; `None` when nothing tells.
    pub fn manager_of(&self, path: &Path, real: &Path, rustup_proxy: bool) -> Option<ManagedBy> {
        let within = |folders: &[PathBuf]| {
            folders
                .iter()
                .any(|folder| covers(folder, path) || covers(folder, real))
        };
        if within(&self.whichcraft_stores) {
            return Some(ManagedBy::Whichcraft);
        }
        if rustup_proxy {
            return Some(ManagedBy::Rustup);
        }
        if within(&self.scoop) {
            return Some(ManagedBy::Scoop);
        }
        if within(&self.chocolatey) {
            return Some(ManagedBy::Chocolatey);
        }
        let program = self.program_of(real).or_else(|| self.program_of(path));
        if program.is_some_and(|program| program.from_winget) {
            return Some(ManagedBy::Winget);
        }
        let is_dotnet = real
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case("dotnet.exe"));
        if is_dotnet
            && self
                .dotnet
                .iter()
                .any(|root| real.parent().is_some_and(|folder| same(root, folder)))
        {
            return Some(ManagedBy::DotnetInstaller);
        }
        program.map(|program| ManagedBy::Program {
            name: match program.name.as_str() {
                // How Git for Windows registers itself, now and in older releases.
                "Git" => "Git for Windows".into(),
                name if name.starts_with("Git version ") => "Git for Windows".into(),
                name => name.into(),
            },
        })
    }

    /// A program can be inside another one's folder, so the innermost folder tells.
    fn program_of(&self, file: &Path) -> Option<&InstalledProgram> {
        self.programs
            .iter()
            .filter(|program| covers(&program.root, file))
            .max_by_key(|program| program.root.components().count())
    }
}

/// Whether `file` is inside `folder`. A whole drive or a relative path covers nothing.
pub fn covers(folder: &Path, file: &Path) -> bool {
    if !folder.is_absolute() || folder.parent().is_none() {
        return false;
    }
    let mut parts = file.components();
    folder.components().all(|part| {
        parts
            .next()
            .is_some_and(|other| part.as_os_str().eq_ignore_ascii_case(other.as_os_str()))
    })
}

fn same(a: &Path, b: &Path) -> bool {
    covers(a, b) && covers(b, a)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn program(root: &str, name: &str) -> InstalledProgram {
        InstalledProgram {
            root: root.into(),
            name: name.into(),
            from_winget: false,
        }
    }

    fn named(name: &str) -> Option<ManagedBy> {
        Some(ManagedBy::Program { name: name.into() })
    }

    fn folders() -> ManagerFolders {
        ManagerFolders {
            whichcraft_stores: vec![r"D:\store".into()],
            scoop: vec![r"C:\Users\me\scoop".into()],
            chocolatey: vec![r"C:\ProgramData\chocolatey".into()],
            programs: vec![
                program(r"C:\Program Files\Git\", "Git"),
                program(r"C:\Program Files\Docker\Docker", "Docker Desktop"),
                InstalledProgram {
                    from_winget: true,
                    ..program(r"E:\packages\DenoLand.Deno_x", "Deno")
                },
            ],
            dotnet: vec![r"C:\Program Files\dotnet\".into()],
        }
    }

    fn at(path: &str) -> Option<ManagedBy> {
        folders().manager_of(Path::new(path), Path::new(path), false)
    }

    #[test]
    fn each_manager_is_known_by_its_own_evidence() {
        assert_eq!(at(r"D:\store\x\zig.exe"), Some(ManagedBy::Whichcraft));
        assert_eq!(
            at(r"c:\users\ME\scoop\shims\kubectl.exe"),
            Some(ManagedBy::Scoop)
        );
        assert_eq!(
            at(r"C:\ProgramData\chocolatey\bin\ninja.exe"),
            Some(ManagedBy::Chocolatey)
        );
        assert_eq!(
            at(r"C:\Program Files\dotnet\dotnet.exe"),
            Some(ManagedBy::DotnetInstaller)
        );
        assert_eq!(
            at(r"C:\Program Files\Docker\Docker\resources\bin\kubectl.exe"),
            named("Docker Desktop")
        );
        assert_eq!(
            at(r"C:\Program Files\Git\usr\bin\perl.exe"),
            named("Git for Windows")
        );
    }

    #[test]
    fn a_winget_package_is_known_wherever_its_folder_is() {
        let link = Path::new(r"C:\Links\deno.exe");
        let real = Path::new(r"E:\packages\DenoLand.Deno_x\deno.exe");
        assert_eq!(
            folders().manager_of(link, real, false),
            Some(ManagedBy::Winget)
        );
        // winget's usual folder alone proves nothing.
        assert_eq!(
            at(r"C:\Users\me\AppData\Local\Microsoft\WinGet\Packages\x\x.exe"),
            None
        );
    }

    #[test]
    fn a_rustup_proxy_is_rustups_even_inside_scoop() {
        let file = Path::new(r"C:\Users\me\scoop\persist\rustup\.cargo\bin\rustc.exe");
        assert_eq!(
            folders().manager_of(file, file, true),
            Some(ManagedBy::Rustup)
        );
    }

    #[test]
    fn the_innermost_program_wins() {
        let mut folders = folders();
        folders.programs = vec![
            program(r"C:\Suite", "Suite"),
            program(r"C:\Suite\tools\cmake", "CMake"),
            program(r"C:\Suite\tools", "Suite tools"),
        ];
        let file = Path::new(r"C:\Suite\tools\cmake\bin\cmake.exe");
        assert_eq!(folders.manager_of(file, file, false), named("CMake"));
    }

    #[test]
    fn older_git_for_windows_puts_its_version_in_the_name() {
        let mut folders = folders();
        folders.programs = vec![program(r"C:\Git", "Git version 2.30.0")];
        let file = Path::new(r"C:\Git\usr\bin\perl.exe");
        assert_eq!(
            folders.manager_of(file, file, false),
            named("Git for Windows")
        );
    }

    #[test]
    fn nothing_is_guessed() {
        assert_eq!(at(r"C:\tools\scoop.exe"), None);
        assert_eq!(at(r"C:\Program Files\Git LFS\gh.exe"), None);
        assert_eq!(at(r"C:\Program Files\dotnet\other\dotnet.exe"), None);
        let mut folders = folders();
        folders.programs = vec![program(r"C:\", "Careless"), program("tools", "Relative")];
        let file = Path::new(r"C:\tools\gh.exe");
        assert_eq!(folders.manager_of(file, file, false), None);
    }
}
