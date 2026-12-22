//! The environment a newly started process gets, and running processes with exactly that.

use std::collections::HashMap;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use crate::error::WhichcraftError;
use crate::whichcraft::ports::process::{ProcessRunner, ProcessSpec};
use crate::whichcraft::tools::kill_on_exit::KillOnExit;

const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const CREATE_DEFAULT_ERROR_MODE: u32 = 0x0400_0000;
/// Far more than any version text; reading stops here.
const MAX_OUTPUT: u64 = 64 * 1024;

/// What Windows builds from the registry for this user (CreateEnvironmentBlock without
/// inheritance), i.e. what a process started from Explorer would get after an apply.
pub fn fresh_environment() -> Result<HashMap<String, String>, WhichcraftError> {
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::Security::TOKEN_QUERY;
    use windows_sys::Win32::System::Environment::{
        CreateEnvironmentBlock, DestroyEnvironmentBlock,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    let mut token: HANDLE = std::ptr::null_mut();
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
        return Err(WhichcraftError::InvalidInput(
            "OpenProcessToken failed".into(),
        ));
    }
    let mut block: *mut std::ffi::c_void = std::ptr::null_mut();
    let ok = unsafe { CreateEnvironmentBlock(&mut block, token, 0) };
    unsafe { CloseHandle(token) };
    if ok == 0 {
        return Err(WhichcraftError::InvalidInput(
            "CreateEnvironmentBlock failed".into(),
        ));
    }
    let mut env = HashMap::new();
    let mut p = block as *const u16;
    unsafe {
        loop {
            let mut len = 0;
            while *p.add(len) != 0 {
                len += 1;
            }
            if len == 0 {
                break;
            }
            let entry = String::from_utf16_lossy(std::slice::from_raw_parts(p, len));
            // Skip the leading '=' of hidden per-drive entries such as "=C:=C:\".
            if let Some(eq) = entry[1..].find('=').map(|i| i + 1) {
                env.insert(entry[..eq].to_string(), entry[eq + 1..].to_string());
            }
            p = p.add(len + 1);
        }
        DestroyEnvironmentBlock(block);
    }
    Ok(env)
}

fn command(spec: &ProcessSpec) -> Command {
    let mut cmd = Command::new(&spec.program);
    cmd.args(&spec.args)
        .env_clear()
        .envs(&spec.env)
        .current_dir(&spec.cwd);
    cmd
}

fn emptied(folder: &Path) -> Result<PathBuf, WhichcraftError> {
    std::fs::create_dir_all(folder)?;
    if std::fs::read_dir(folder)?.next().is_some() {
        std::fs::remove_dir_all(folder)?;
        std::fs::create_dir(folder)?;
    }
    Ok(folder.to_path_buf())
}

/// Windows shows a dialog when a program cannot start, for example because a DLL is missing.
/// Programs inherit this setting, so a broken tool fails quietly instead.
fn no_error_dialogs() {
    use windows_sys::Win32::System::Diagnostics::Debug::{
        GetErrorMode, SetErrorMode, SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX,
    };
    unsafe { SetErrorMode(GetErrorMode() | SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX) };
}

fn output_within(spec: &ProcessSpec, limit: Duration) -> std::io::Result<String> {
    use std::io::{Error, ErrorKind, Read};
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Foundation::WAIT_OBJECT_0;
    use windows_sys::Win32::System::Threading::WaitForSingleObject;

    no_error_dialogs();
    let mut child = command(spec)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let job = match KillOnExit::attach(&child) {
        Ok(job) => Some(job),
        // A process that is already done cannot join the job, and does not need to.
        Err(_) if child.try_wait()?.is_some() => None,
        Err(e) => {
            let _ = child.kill();
            return Err(e);
        }
    };
    let stdout = child.stdout.take().expect("stdout is piped");
    let (send, printed) = std::sync::mpsc::channel();
    // A thread, because a process that fills the pipe waits for it to be read before it ends.
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stdout.take(MAX_OUTPUT).read_to_end(&mut bytes);
        let _ = send.send(bytes);
    });
    let millis = u32::try_from(limit.as_millis()).unwrap_or(u32::MAX - 1);
    let ended = unsafe { WaitForSingleObject(child.as_raw_handle(), millis) } == WAIT_OBJECT_0;
    // Ends the process if it is still running, and in any case what it left behind, which would
    // otherwise hold the pipe open.
    drop(job);
    let status = child.wait()?;
    if !ended {
        return Err(Error::new(ErrorKind::TimedOut, "took too long"));
    }
    if !status.success() {
        return Err(Error::other(status.to_string()));
    }
    let bytes = printed
        .recv_timeout(Duration::from_secs(1))
        .map_err(|_| Error::other("its output did not end"))?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

pub struct WinProcessRunner;

impl ProcessRunner for WinProcessRunner {
    fn spawn(&self, spec: &ProcessSpec) -> Result<(), WhichcraftError> {
        command(spec)
            // The user's own programs keep the dialogs `no_error_dialogs` turns off for this app.
            .creation_flags(CREATE_NEW_CONSOLE | CREATE_DEFAULT_ERROR_MODE)
            .spawn()
            .map(|_| ())
            .map_err(|e| WhichcraftError::InvalidInput(format!("start {}: {e}", spec.program)))
    }

    fn fresh_environment(&self) -> Result<HashMap<String, String>, WhichcraftError> {
        fresh_environment()
    }

    fn output_within(
        &self,
        spec: &ProcessSpec,
        limit: Duration,
    ) -> Result<String, WhichcraftError> {
        output_within(spec, limit)
            .map_err(|e| WhichcraftError::InvalidInput(format!("run {}: {e}", spec.program)))
    }

    fn empty_folder(&self) -> Result<PathBuf, WhichcraftError> {
        let base = dirs_next::data_local_dir()
            .ok_or_else(|| WhichcraftError::InvalidInput("no local app data folder".into()))?;
        emptied(&base.join("Whichcraft").join("version-checks"))
    }

    fn open_folder(&self, folder: &std::path::Path) -> Result<(), WhichcraftError> {
        // Explorer opens (runs) a file it is given, so only folders are accepted.
        if !folder.is_dir() {
            return Err(WhichcraftError::InvalidInput(format!(
                "not a folder: {}",
                folder.display()
            )));
        }
        Command::new("explorer.exe")
            .arg(folder)
            .spawn()
            .map(|_| ())
            .map_err(|e| WhichcraftError::InvalidInput(format!("open {}: {e}", folder.display())))
    }

    fn output(&self, spec: &ProcessSpec) -> Result<String, WhichcraftError> {
        let out = command(spec)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| WhichcraftError::InvalidInput(format!("run {}: {e}", spec.program)))?;
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::whichcraft::adapters::local::LocalMachine;
    use crate::whichcraft::application::terminal::shell_check;
    use crate::whichcraft::domain::settings::TerminalKind;
    use crate::whichcraft::domain::ToolKind;

    fn cmd(script: &str, folder: &Path) -> ProcessSpec {
        ProcessSpec {
            program: "cmd.exe".into(),
            args: ["/d", "/c", script].map(String::from).to_vec(),
            env: fresh_environment().unwrap(),
            cwd: folder.into(),
        }
    }

    #[test]
    fn output_within_returns_what_a_quick_process_prints() {
        let dir = tempfile::tempdir().unwrap();
        let out = WinProcessRunner
            .output_within(&cmd("echo 1.2.3", dir.path()), Duration::from_secs(20))
            .unwrap();
        assert_eq!(out.trim(), "1.2.3");
    }

    #[test]
    fn output_within_fails_when_the_process_reports_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let spec = cmd("echo 1.2.3& exit /b 3", dir.path());
        assert!(WinProcessRunner
            .output_within(&spec, Duration::from_secs(20))
            .is_err());
        // Check shell reads what a failing shell printed, so `output` must keep returning it.
        assert_eq!(WinProcessRunner.output(&spec).unwrap().trim(), "1.2.3");
    }

    #[test]
    fn output_within_ends_a_slow_process_and_what_it_started() {
        let dir = tempfile::tempdir().unwrap();
        // The grandchild would write the file after the limit has passed.
        let spec = cmd(
            "cmd /d /c \"ping -n 4 127.0.0.1 >nul & echo late>late.txt\"",
            dir.path(),
        );
        let started = std::time::Instant::now();
        assert!(WinProcessRunner
            .output_within(&spec, Duration::from_secs(1))
            .is_err());
        assert!(started.elapsed() < Duration::from_millis(2500));
        std::thread::sleep(Duration::from_secs(4));
        assert!(!dir.path().join("late.txt").exists());
    }

    #[test]
    fn output_within_does_not_wait_for_what_the_process_left_running() {
        let dir = tempfile::tempdir().unwrap();
        let spec = cmd("start /b ping -n 20 127.0.0.1 & echo 1.2.3", dir.path());
        let started = std::time::Instant::now();
        let out = WinProcessRunner
            .output_within(&spec, Duration::from_secs(10))
            .unwrap();
        assert!(out.contains("1.2.3"), "{out}");
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn the_empty_folder_loses_what_a_tool_left_in_it() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("a").join("empty");
        assert_eq!(emptied(&folder).unwrap(), folder);
        std::fs::create_dir(folder.join("sub")).unwrap();
        std::fs::write(folder.join("sub").join("package.json"), "{}").unwrap();
        emptied(&folder).unwrap();
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0);
    }

    /// Reads the registry and runs hidden shells (no writes). `cargo test contract_shell -- --ignored --nocapture`
    #[test]
    #[ignore = "contract: builds the real environment and runs PowerShell and cmd"]
    fn contract_shell_check_on_this_machine() {
        let env = fresh_environment().unwrap();
        assert!(env.keys().any(|k| k.eq_ignore_ascii_case("Path")));
        let home = std::env::var("USERPROFILE").unwrap();
        for shell in [TerminalKind::PowerShell, TerminalKind::Cmd] {
            let check = shell_check(
                &crate::env_backend::WinregBackend,
                &LocalMachine,
                &WinProcessRunner,
                shell,
                ToolKind::Node,
                env.clone(),
                std::path::Path::new(&home),
            )
            .unwrap();
            println!("{check:?}");
            assert!(check.matches, "{shell:?}: {check:?}");
        }
    }
}
