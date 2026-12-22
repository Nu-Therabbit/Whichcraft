//! Fakes for the smaller ports: UAC, the SDK locators and starting processes.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::error::WhichcraftError;
use crate::whichcraft::ports::elevator::{ElevatedOutcome, ElevatedRequest, Elevator};
use crate::whichcraft::ports::process::{ProcessRunner, ProcessSpec};
use crate::whichcraft::ports::sdk::SdkProbe;

/// A user who always declines UAC; for use cases that should never need it.
pub struct DeclinesUac;

impl Elevator for DeclinesUac {
    fn apply_system(&self, _request: &ElevatedRequest) -> Result<ElevatedOutcome, WhichcraftError> {
        Ok(ElevatedOutcome::Cancelled)
    }
}

/// No launcher, no Visual Studio, no Windows SDK.
pub struct NoSdks;

impl SdkProbe for NoSdks {
    fn py_launcher_list(&self) -> Option<String> {
        None
    }
    fn python_store_alias(&self) -> Option<PathBuf> {
        None
    }
    fn vswhere_json(&self) -> Option<String> {
        None
    }
    fn windows_kits_root(&self) -> Option<PathBuf> {
        None
    }
}

/// Records what would have been started or opened.
#[derive(Default)]
pub struct FakeProcessRunner {
    pub spawned: Mutex<Vec<ProcessSpec>>,
    pub opened: Mutex<Vec<PathBuf>>,
    pub environment: HashMap<String, String>,
    /// What each program prints, by program or by program and arguments; one that is not here fails.
    pub replies: Mutex<HashMap<String, String>>,
    /// Every `output_within` call with its limit.
    pub asked: Mutex<Vec<(ProcessSpec, Duration)>>,
    /// How long each `output_within` call takes, and the most that ran at once.
    pub delay: Duration,
    pub running: Mutex<(usize, usize)>,
    pub no_empty_folder: bool,
}

impl FakeProcessRunner {
    pub fn reply(&self, program: &str, stdout: &str) {
        let mut replies = self.replies.lock().unwrap();
        replies.insert(program.to_ascii_lowercase(), stdout.into());
    }
}

impl ProcessRunner for Arc<FakeProcessRunner> {
    fn spawn(&self, spec: &ProcessSpec) -> Result<(), WhichcraftError> {
        self.spawned.lock().unwrap().push(spec.clone());
        Ok(())
    }
    fn output(&self, _spec: &ProcessSpec) -> Result<String, WhichcraftError> {
        Ok(String::new())
    }
    fn output_within(
        &self,
        spec: &ProcessSpec,
        limit: Duration,
    ) -> Result<String, WhichcraftError> {
        self.asked.lock().unwrap().push((spec.clone(), limit));
        {
            let mut running = self.running.lock().unwrap();
            running.0 += 1;
            running.1 = running.1.max(running.0);
        }
        std::thread::sleep(self.delay);
        self.running.lock().unwrap().0 -= 1;
        let replies = self.replies.lock().unwrap();
        replies
            .get(&format!("{} {}", spec.program, spec.args.join(" ")).to_ascii_lowercase())
            .or_else(|| replies.get(&spec.program.to_ascii_lowercase()))
            .cloned()
            .ok_or_else(|| WhichcraftError::InvalidInput(format!("{} failed", spec.program)))
    }
    fn empty_folder(&self) -> Result<PathBuf, WhichcraftError> {
        if self.no_empty_folder {
            return Err(WhichcraftError::InvalidInput("the folder is in use".into()));
        }
        Ok(r"C:\app\empty".into())
    }
    fn fresh_environment(&self) -> Result<HashMap<String, String>, WhichcraftError> {
        Ok(self.environment.clone())
    }
    fn open_folder(&self, folder: &Path) -> Result<(), WhichcraftError> {
        self.opened.lock().unwrap().push(folder.to_path_buf());
        Ok(())
    }
}

/// Removes from a `FakeMachine`: managed installs through the store layout, the rest by folder.
pub struct MachineUninstaller(pub Arc<super::FakeMachine>);

impl crate::whichcraft::ports::uninstaller::Uninstaller for MachineUninstaller {
    fn run_uninstaller(
        &self,
        _program: &str,
        _args: &[String],
    ) -> Result<crate::whichcraft::ports::uninstaller::RunOutcome, WhichcraftError> {
        Ok(crate::whichcraft::ports::uninstaller::RunOutcome::Finished)
    }
    fn recycle_folder(&self, folder: &Path) -> Result<(), WhichcraftError> {
        self.0.remove_tree(folder);
        Ok(())
    }
    fn uninstall_managed(
        &self,
        store: &Path,
        tool: &crate::whichcraft::domain::managed_tool::ManagedToolRef,
        version: &str,
    ) -> Result<(), WhichcraftError> {
        if let Some(dir) = crate::whichcraft::domain::store_layout::mise_installs_dir(store, tool) {
            self.0.remove_tree(&dir.join(version));
        }
        Ok(())
    }
}
