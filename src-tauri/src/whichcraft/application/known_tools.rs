//! Which known tools a new process would find on PATH. Only looks at files; it starts nothing.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::env_store::EnvBackend;
use crate::error::WhichcraftError;
use crate::model::EnvValue;
use crate::path_manage::{check_command_with, expand_once, CommandHit};
use crate::whichcraft::domain::env::get_var;
use crate::whichcraft::domain::known_tool::{KnownTool, KNOWN_TOOLS};
use crate::whichcraft::ports::machine::Machine;

/// One copy of a tool's command.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CommandCopy {
    pub path: String,
    pub directory: String,
    /// The file that runs instead, when `path` is a link or one of Scoop's shims.
    pub target: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct KnownToolView {
    pub id: String,
    pub name: String,
    pub commands: Vec<String>,
    /// The copy that runs.
    pub effective: CommandCopy,
    /// Copies an earlier PATH entry hides, in PATH order.
    pub shadowed: Vec<CommandCopy>,
}

pub fn find_known_tools<B: EnvBackend>(
    backend: &B,
    machine: &dyn Machine,
) -> Result<Vec<KnownToolView>, WhichcraftError> {
    let path = |vars: HashMap<String, EnvValue>| {
        get_var(&vars, "Path")
            .map(|v| v.value.clone())
            .unwrap_or_default()
    };
    let user = path(backend.read_user()?);
    let system = path(backend.read_system()?);
    let pathext = machine.env_var("PATHEXT").unwrap_or_default();
    // The same lookup, expansion and existence test as Check command, so the two always agree.
    let hits = |command: &str| {
        check_command_with(
            command,
            &user,
            &system,
            &pathext,
            |raw| expand_once(raw, |name| machine.env_var(name)),
            |file| machine.dir_exists(file),
        )
        .hits
    };
    Ok(KNOWN_TOOLS
        .iter()
        .filter_map(|tool| {
            tool.commands
                .iter()
                .find_map(|command| view(tool, command, &hits(command), machine))
        })
        .collect())
}

fn view(
    tool: &KnownTool,
    command: &str,
    hits: &[CommandHit],
    machine: &dyn Machine,
) -> Option<KnownToolView> {
    let mut real_files: Vec<String> = Vec::new();
    let mut copies = hits.iter().filter_map(|hit| {
        let copy = command_copy(command, hit, machine);
        let real = real_file(machine, &copy).to_string_lossy().to_lowercase();
        // PATH often names a folder twice, or a link and the folder it leads to.
        if real_files.contains(&real) {
            return None;
        }
        real_files.push(real);
        Some(copy)
    });
    Some(KnownToolView {
        id: tool.id.into(),
        name: tool.name.into(),
        commands: tool.commands.iter().map(|c| c.to_string()).collect(),
        effective: copies.next()?,
        shadowed: copies.collect(),
    })
}

fn command_copy(command: &str, hit: &CommandHit, machine: &dyn Machine) -> CommandCopy {
    let base = hit.directory.trim_end_matches(['\\', '/']);
    // The lookup spells extensions as PATHEXT does, in capitals; files on disk rarely are.
    let extension = hit.matched_file[command.len()..].to_ascii_lowercase();
    let path = format!(r"{base}\{command}{extension}");
    let target = resolved(machine, &path)
        .map(|real| real.to_string_lossy().into_owned())
        .filter(|real| real.to_lowercase() != path.to_lowercase())
        .or_else(|| shim_target(machine, Path::new(&path)));
    CommandCopy {
        path,
        // `C:` alone would mean the current folder of that drive.
        directory: if base.ends_with(':') {
            format!(r"{base}\")
        } else {
            base.into()
        },
        target,
    }
}

/// The file one of Scoop's shims starts. The `.shim` beside it says so in a line such as
/// `path = "C:\Users\me\scoop\apps\deno\current\deno.exe"` (`shim` in Scoop's lib/core.ps1).
fn shim_target(machine: &dyn Machine, path: &Path) -> Option<String> {
    let is_exe = path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"));
    let shim = path.with_extension("shim");
    if !is_exe || !machine.is_file(&shim) {
        return None;
    }
    let text = machine.read_text(&shim)?;
    let target = text
        .trim_start_matches('\u{feff}')
        .lines()
        .find_map(|line| {
            line.trim()
                .strip_prefix("path")?
                .trim_start()
                .strip_prefix('=')
        })?
        .trim()
        .trim_matches('"');
    let file = Path::new(target);
    (file.is_absolute() && machine.is_file(file)).then(|| target.to_string())
}

/// The file behind a copy, after any shim and link.
pub(super) fn real_file(machine: &dyn Machine, copy: &CommandCopy) -> PathBuf {
    let file = copy.target.as_ref().unwrap_or(&copy.path);
    resolved(machine, file).unwrap_or_else(|| file.into())
}

fn resolved(machine: &dyn Machine, path: &str) -> Option<PathBuf> {
    let real = machine.resolve_path(Path::new(path))?;
    Some(without_verbatim_prefix(&real.to_string_lossy()).into())
}

/// The command itself and every file a link or shim leads it to.
pub(super) fn files_behind(machine: &dyn Machine, path: &str) -> Vec<PathBuf> {
    let mut files = vec![PathBuf::from(path)];
    files.extend(resolved(machine, path));
    if let Some(target) = shim_target(machine, Path::new(path)) {
        files.extend(resolved(machine, &target));
        files.push(target.into());
    }
    files
}

/// A variable a new process gets; an empty one counts as not set.
pub(super) fn variable<'a>(env: &'a HashMap<String, String>, name: &str) -> Option<&'a str> {
    env.iter()
        .find(|(set, _)| set.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.as_str())
        .filter(|value| !value.is_empty())
}

/// Windows spells resolved paths `\\?\C:\…` and `\\?\UNC\server\…`, which nobody types.
pub(super) fn without_verbatim_prefix(path: &str) -> String {
    match path.strip_prefix(r"\\?\UNC\") {
        Some(share) => format!(r"\\{share}"),
        None => path.strip_prefix(r"\\?\").unwrap_or(path).to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::env_store::MemBackend;
    use crate::path_manage::{check_command_with, expand_once};
    use crate::whichcraft::fake::FakeMachine;

    const PATHEXT: &str = ".COM;.EXE;.BAT;.CMD";

    fn machine(files: &[&str]) -> FakeMachine {
        let machine = FakeMachine::default();
        machine.set_var("PATHEXT", PATHEXT);
        for file in files {
            machine.add_file(file);
        }
        machine
    }

    fn found(
        system: &'static str,
        user: &'static str,
        machine: &FakeMachine,
    ) -> Vec<KnownToolView> {
        let env = MemBackend::new()
            .with_system([("Path", system)])
            .with_user([("Path", user)]);
        find_known_tools(&env, machine).unwrap()
    }

    fn lower(path: &str) -> String {
        path.to_ascii_lowercase()
    }

    #[test]
    fn only_tools_on_path_are_listed() {
        let machine = machine(&[r"C:\deno\deno.exe", r"C:\off-path\zig.exe"]);
        let tools = found("", r"C:\deno", &machine);
        assert_eq!(tools.len(), 1);
        assert_eq!(tools[0].name, "Deno");
        assert_eq!(lower(&tools[0].effective.path), r"c:\deno\deno.exe");
        assert_eq!(tools[0].effective.directory, r"C:\deno");
        assert_eq!(tools[0].effective.target, None);
    }

    #[test]
    fn the_system_copy_runs_and_the_user_copy_is_shadowed() {
        let machine = machine(&[r"C:\mine\gh.exe", r"C:\all\gh.exe"]);
        let tools = found(r"C:\all", r"C:\mine", &machine);
        assert_eq!(lower(&tools[0].effective.path), r"c:\all\gh.exe");
        assert_eq!(tools[0].shadowed.len(), 1);
        assert_eq!(lower(&tools[0].shadowed[0].path), r"c:\mine\gh.exe");
    }

    #[test]
    fn a_tool_with_several_commands_is_one_row() {
        let machine = machine(&[r"C:\cargo\cargo.exe", r"C:\cargo\rustc.exe"]);
        let tools = found("", r"C:\cargo", &machine);
        assert_eq!(tools.len(), 1);
        assert_eq!(tools[0].commands, ["rustc", "cargo", "rustup"]);
    }

    #[test]
    fn a_tool_is_found_by_any_of_its_commands() {
        let machine = machine(&[r"C:\cargo\cargo.exe"]);
        let tools = found("", r"C:\cargo", &machine);
        assert_eq!(tools[0].id, "rust");
        assert_eq!(lower(&tools[0].effective.path), r"c:\cargo\cargo.exe");
    }

    #[test]
    fn a_link_shows_the_file_it_leads_to() {
        let machine = machine(&[]);
        machine.add_file_link(r"C:\Links\deno.exe", r"C:\Packages\Deno\deno.exe");
        let tools = found("", r"C:\Links", &machine);
        assert_eq!(
            tools[0].effective.target.as_deref(),
            Some(r"C:\Packages\Deno\deno.exe")
        );
    }

    #[test]
    fn a_scoop_shim_shows_the_file_it_starts() {
        let real = r"C:\Users\me\scoop\apps\deno\current\deno.exe";
        let machine = machine(&[r"C:\Users\me\scoop\shims\deno.exe", real]);
        machine.add_text_file(
            r"C:\Users\me\scoop\shims\deno.shim",
            &format!("path = \"{real}\"\r\nargs = --quiet\r\n"),
        );
        // Scoop's own folder for the app is on PATH too: still one copy.
        let tools = found(
            "",
            r"C:\Users\me\scoop\shims;C:\Users\me\scoop\apps\deno\current",
            &machine,
        );
        assert_eq!(tools[0].effective.target.as_deref(), Some(real));
        assert!(tools[0].shadowed.is_empty());
    }

    #[test]
    fn a_broken_shim_is_shown_as_itself() {
        for text in [
            "",
            "nonsense",
            "path = \"C:\\gone\\deno.exe\"",
            "path = deno.exe",
        ] {
            let machine = machine(&[r"C:\shims\deno.exe"]);
            machine.add_text_file(r"C:\shims\deno.shim", text);
            let tools = found("", r"C:\shims", &machine);
            assert_eq!(lower(&tools[0].effective.path), r"c:\shims\deno.exe");
            assert_eq!(tools[0].effective.target, None, "{text}");
        }
    }

    #[test]
    fn a_shim_file_says_nothing_about_a_script_beside_it() {
        let machine = machine(&[r"C:\x\deno.cmd", r"C:\real\deno.exe"]);
        machine.add_text_file(r"C:\x\deno.shim", r#"path = "C:\real\deno.exe""#);
        let tools = found("", r"C:\x", &machine);
        assert_eq!(tools[0].effective.target, None);
    }

    #[test]
    fn the_same_file_reached_twice_is_one_copy() {
        let machine = machine(&[r"C:\Packages\Deno\deno.exe"]);
        machine.add_file_link(r"C:\Links\deno.exe", r"C:\Packages\Deno\deno.exe");
        let tools = found(
            r"C:\Links",
            r"C:\Packages\Deno;C:\packages\deno\;C:\Links",
            &machine,
        );
        assert_eq!(lower(&tools[0].effective.path), r"c:\links\deno.exe");
        assert!(tools[0].shadowed.is_empty(), "{:?}", tools[0].shadowed);
    }

    #[test]
    fn a_tool_in_a_drive_root_keeps_the_root_as_its_folder() {
        let machine = machine(&[r"D:\gh.exe"]);
        let tools = found("", r"D:\", &machine);
        assert_eq!(tools[0].effective.path, r"D:\gh.exe");
        assert_eq!(tools[0].effective.directory, r"D:\");
    }

    #[test]
    fn a_script_counts_as_the_command() {
        let machine = machine(&[r"C:\maven\bin\mvn", r"C:\maven\bin\mvn.cmd"]);
        let tools = found("", r"C:\maven\bin", &machine);
        assert_eq!(lower(&tools[0].effective.path), r"c:\maven\bin\mvn.cmd");
    }

    #[test]
    fn a_row_names_the_file_check_command_names() {
        let machine = machine(&[
            r"C:\Users\me\bin\docker.exe",
            r"C:\one\docker.cmd",
            r"C:\two\docker.exe",
        ]);
        machine.set_var("USERPROFILE", r"C:\Users\me");
        // Check command does not look inside a variable's value, so this folder is not on its PATH.
        machine.set_var("TOOLS", r"%USERPROFILE%\tools");
        machine.add_file(r"C:\Users\me\tools\docker.exe");
        let (system, user) = (
            r"%TOOLS%;C:\none; C:\one ;",
            r"%USERPROFILE%\bin;%NOPE%\x;C:\two\",
        );
        let checked = check_command_with(
            "docker",
            user,
            system,
            PATHEXT,
            |raw| expand_once(raw, |name| machine.env_var(name)),
            |path| machine.dir_exists(path),
        );
        let expected: Vec<String> = checked
            .hits
            .iter()
            .map(|h| {
                lower(&format!(
                    r"{}\{}",
                    h.directory.trim_end_matches('\\'),
                    h.matched_file
                ))
            })
            .collect();
        assert_eq!(expected.len(), 3);

        let tools = found(system, user, &machine);
        let row: Vec<String> = std::iter::once(&tools[0].effective)
            .chain(&tools[0].shadowed)
            .map(|copy| lower(&copy.path))
            .collect();
        assert_eq!(row, expected);
    }

    /// Reads this machine (no writes). `cargo test contract_known_tools -- --ignored --nocapture`
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn contract_known_tools_agree_with_check_command() {
        use crate::whichcraft::adapters::local::LocalMachine;
        let env = crate::env_backend::WinregBackend;
        let tools = find_known_tools(&env, &LocalMachine).unwrap();
        assert!(tools.iter().any(|t| t.id == "rust"));
        for tool in tools {
            println!("{tool:#?}");
            let file = tool.effective.path.rsplit('\\').next().unwrap();
            let command = file.rsplit_once('.').unwrap().0;
            let first = &crate::path_manage::check_command(command).unwrap().hits[0];
            let checked = format!(
                r"{}\{}",
                first.directory.trim_end_matches('\\'),
                first.matched_file
            );
            assert_eq!(lower(&tool.effective.path), lower(&checked));
        }
    }
}
