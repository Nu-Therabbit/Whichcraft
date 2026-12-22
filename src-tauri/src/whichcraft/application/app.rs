//! The use cases the app offers, each one call. `App` holds one implementation of every port; the
//! composition root builds it from the Windows adapters and tests build it from fakes (ADR-0005).

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::env_store::EnvBackend;
use crate::error::WhichcraftError;
use crate::whichcraft::application::catalog::INSTALLATION_WRITE;
use crate::whichcraft::application::known_tool_managers::{find_known_tool_managers, CopyManager};
use crate::whichcraft::application::known_tool_versions::{read_known_tool_versions, CopyVersion};
use crate::whichcraft::application::known_tools::{find_known_tools, KnownToolView};
use crate::whichcraft::application::path_cleanup::{build_path_cleanup_plan, PathCleanupPlan};
use crate::whichcraft::application::profiles::{plan_profile_apply, profile_status};
use crate::whichcraft::application::recovery::{
    inspect_pending, resume_pending, roll_back_pending, RecoveryView,
};
use crate::whichcraft::application::supplemental_inventory::{
    android_inventory, msvc_inventory, python_supplemental, AndroidInventory, MsvcInventory,
    PythonSupplementalView,
};
use crate::whichcraft::application::terminal::{open_terminal, shell_check, ShellCheck};
use crate::whichcraft::application::tool_apply::{
    apply_tool_plan, apply_tool_plan_elevated, create_tool_plan, ApplyToolResult,
};
use crate::whichcraft::application::tool_inventory::{
    list_tool_installations, with_missing_selection,
};
use crate::whichcraft::application::undo::{undo_last_apply, UndoResult};
use crate::whichcraft::application::uninstall::{
    dismiss_unfinished_uninstall, folder_refusal, in_use_reason, leftover_installation,
    plan_uninstall, protected_folders, recycle_leftover, result_on_disk, unfinished_uninstalls,
    uninstall, PlanInputs, UninstallPlan, UninstallPorts,
};
use crate::whichcraft::application::update::{install_and_plan, UpdateResult};
use crate::whichcraft::domain::managed_tool::ManagedToolRef;
use crate::whichcraft::domain::profiles::{
    missing_pins, profiles_using, repoint_profiles, tool_ref_for_pin, MissingPin,
    ProfileMatchStatus, ToolProfile,
};
use crate::whichcraft::domain::settings::WhichcraftSettings;
use crate::whichcraft::domain::uninstall::{
    LeftoverFolder, UninstallMethod, UninstallOutcome, UninstallRecord,
};
use crate::whichcraft::domain::versions::{
    estimated_disk_bytes, update_candidates, RemoteVersion, UpdateCandidate,
};
use crate::whichcraft::domain::{ToolApplyPlan, ToolInstallation, ToolInstallationView, ToolKind};
use crate::whichcraft::ports::elevator::Elevator;
use crate::whichcraft::ports::installer_catalog::{
    owning_entry, InstallerCatalog, InstallerCatalogSource,
};
use crate::whichcraft::ports::installer_lifecycle::{InstallerLifecycle, MiseStatus};
use crate::whichcraft::ports::machine::Machine;
use crate::whichcraft::ports::operation_ids::OperationIds;
use crate::whichcraft::ports::process::ProcessRunner;
use crate::whichcraft::ports::sdk::SdkProbe;
use crate::whichcraft::ports::store::Store;
use crate::whichcraft::ports::tool_manager::{ToolManager, ToolManagers};
use crate::whichcraft::ports::uninstaller::Uninstaller;
use crate::whichcraft::ports::usage_probe::UsageProbe;
use crate::whichcraft::tools::paths_equal;

const ALL_TOOLS: [ToolKind; 6] = [
    ToolKind::Java,
    ToolKind::Node,
    ToolKind::Python,
    ToolKind::Go,
    ToolKind::Flutter,
    ToolKind::Git,
];

pub struct App<B: EnvBackend> {
    pub env: B,
    pub store: Box<dyn Store>,
    pub machine: Box<dyn Machine>,
    pub catalogs: Box<dyn InstallerCatalogSource>,
    pub tools: Box<dyn ToolManagers>,
    pub elevator: Box<dyn Elevator>,
    pub usage: Box<dyn UsageProbe>,
    pub uninstaller: Box<dyn Uninstaller>,
    pub sdk: Box<dyn SdkProbe>,
    pub processes: Box<dyn ProcessRunner>,
    pub ids: Box<dyn OperationIds>,
    pub installer_lifecycle: Box<dyn InstallerLifecycle>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DownloadSize {
    /// `None` when it cannot be known before installing.
    pub download_bytes: Option<u64>,
    /// Estimated space once unpacked, where known (Flutter, I-9).
    pub disk_bytes: Option<u64>,
}

/// Takes the caller's settings but keeps the store history on disk: a changed store is
/// switched to (the old one stays listed), and a missing history is not taken as "forget it".
pub fn merge_settings(
    current: WhichcraftSettings,
    incoming: WhichcraftSettings,
) -> WhichcraftSettings {
    let mut merged = current;
    merged.install_store_confirmed |= incoming.install_store_confirmed;
    merged.switch_install_store(incoming.install_store);
    merged.scan_roots = incoming.scan_roots;
    merged.terminal = incoming.terminal;
    merged.recent_repositories = incoming.recent_repositories.into_iter().take(20).collect();
    merged
}

impl<B: EnvBackend> App<B> {
    // --- pinned mise lifecycle (install page / prepare-on-start) ---

    pub fn mise_status(&self) -> Result<MiseStatus, WhichcraftError> {
        self.installer_lifecycle.mise_status()
    }

    pub fn prepare_mise(&self) -> Result<bool, WhichcraftError> {
        self.installer_lifecycle.prepare_mise()
    }

    // --- inventory and settings ---

    /// The installations of `tool`, with the remembered choice shown even if it vanished (D-5).
    pub fn list_tools(&self, tool: ToolKind) -> Result<Vec<ToolInstallationView>, WhichcraftError> {
        self.list_tools_with_refresh(tool, false)
    }

    /// A user-requested rescan must observe external installer changes immediately.
    pub fn list_tools_with_refresh(
        &self,
        tool: ToolKind,
        refresh_catalog: bool,
    ) -> Result<Vec<ToolInstallationView>, WhichcraftError> {
        if refresh_catalog {
            self.catalogs.invalidate();
        }
        let selection = self.store.selection(tool)?;
        let catalog = self.catalogs.load()?;
        let views = list_tool_installations(
            &self.env,
            &*self.store,
            &*self.machine,
            &*catalog,
            tool,
            selection.as_ref().map(|s| s.root.as_path()),
        )?;
        Ok(with_missing_selection(views, selection.as_ref()))
    }

    pub fn settings(&self) -> Result<WhichcraftSettings, WhichcraftError> {
        self.store.settings()
    }

    pub fn save_settings(&self, incoming: WhichcraftSettings) -> Result<(), WhichcraftError> {
        self.store
            .save_settings(&merge_settings(self.store.settings()?, incoming))
    }

    // --- switching, Undo, recovery ---

    pub fn plan_switch(
        &self,
        tool: ToolKind,
        root: &Path,
    ) -> Result<ToolApplyPlan, WhichcraftError> {
        let installation = self
            .list_tools(tool)?
            .into_iter()
            .find(|v| v.installation.root == root)
            .map(|v| v.installation)
            .ok_or_else(|| {
                WhichcraftError::InvalidInput(format!("unknown {tool:?} root: {}", root.display()))
            })?;
        create_tool_plan(&self.env, &*self.machine, &installation, &*self.ids)
    }

    /// Applies a plan; with `elevate`, the System part goes through UAC.
    pub fn apply(
        &self,
        plan: &ToolApplyPlan,
        elevate: bool,
    ) -> Result<ApplyToolResult, WhichcraftError> {
        if elevate {
            apply_tool_plan_elevated(&self.env, &*self.store, &*self.ids, &*self.elevator, plan)
        } else {
            apply_tool_plan(&self.env, &*self.store, &*self.ids, plan)
        }
    }

    pub fn undo(&self) -> Result<UndoResult, WhichcraftError> {
        undo_last_apply(&self.env, &*self.store, Some(&*self.elevator))
    }

    pub fn recovery_status(&self) -> Result<Option<RecoveryView>, WhichcraftError> {
        inspect_pending(&self.env, &*self.store)
    }

    pub fn resume(&self, journal_id: &str) -> Result<(), WhichcraftError> {
        resume_pending(&self.env, &*self.store, Some(&*self.elevator), journal_id)
    }

    pub fn roll_back(&self, journal_id: &str) -> Result<UndoResult, WhichcraftError> {
        roll_back_pending(&self.env, &*self.store, Some(&*self.elevator), journal_id)
    }

    pub fn plan_path_cleanup(&self) -> Result<PathCleanupPlan, WhichcraftError> {
        build_path_cleanup_plan(&self.env, &*self.machine, &*self.ids)
    }

    // --- terminal ---

    fn home(&self) -> PathBuf {
        self.machine
            .env_var("USERPROFILE")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("C:\\"))
    }

    /// Opens the configured terminal with the environment a new process gets from the registry.
    pub fn open_terminal(&self) -> Result<(), WhichcraftError> {
        let kind = self.store.settings()?.terminal;
        open_terminal(
            &*self.processes,
            kind,
            &self.home(),
            self.processes.fresh_environment()?,
        )
    }

    /// What the configured shell runs for `tool` after loading its profile, next to the effective one.
    pub fn shell_check(&self, tool: ToolKind) -> Result<ShellCheck, WhichcraftError> {
        let kind = self.store.settings()?.terminal;
        let env = self.processes.fresh_environment()?;
        shell_check(
            &self.env,
            &*self.machine,
            &*self.processes,
            kind,
            tool,
            env,
            &self.home(),
        )
    }

    pub fn open_folder(&self, folder: &Path) -> Result<(), WhichcraftError> {
        self.processes.open_folder(folder)
    }

    // --- installing and updating ---

    fn tool_manager(&self) -> Result<Box<dyn ToolManager>, WhichcraftError> {
        Ok(self.tools.for_store(&self.store.settings()?.install_store))
    }

    /// The installer for anything that downloads into the install store. Every install path goes
    /// through here, so none can skip asking where installed tools go (I-5).
    fn installing_manager(&self) -> Result<Box<dyn ToolManager>, WhichcraftError> {
        let settings = self.store.settings()?;
        if !settings.install_store_confirmed {
            return Err(WhichcraftError::InvalidInput(
                "Choose where Whichcraft keeps the tools it installs before installing".into(),
            ));
        }
        Ok(self.tools.for_store(&settings.install_store))
    }

    pub fn remote_versions(&self, tool: ToolKind) -> Result<Vec<RemoteVersion>, WhichcraftError> {
        self.tool_manager()?
            .list_remote(&ManagedToolRef::integrated(tool)?)
    }

    pub fn download_size(
        &self,
        tool: ToolKind,
        version: &str,
    ) -> Result<DownloadSize, WhichcraftError> {
        let download_bytes = self
            .tool_manager()?
            .download_size(&ManagedToolRef::integrated(tool)?, version)?;
        Ok(DownloadSize {
            download_bytes,
            disk_bytes: download_bytes.and_then(|b| estimated_disk_bytes(tool, b)),
        })
    }

    pub fn install(&self, tool: ToolKind, version: &str) -> Result<PathBuf, WhichcraftError> {
        let _guard = INSTALLATION_WRITE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let result = self
            .installing_manager()?
            .install(&ManagedToolRef::integrated(tool)?, version);
        self.catalogs.invalidate();
        result
    }

    /// Newer releases in the same line as the installations of `tool` (ticket 16).
    pub fn update_candidates(
        &self,
        tool: ToolKind,
    ) -> Result<Vec<UpdateCandidate>, WhichcraftError> {
        let mut views = self.list_tools(tool)?;
        if tool == ToolKind::Java {
            let temurin = ManagedToolRef::integrated(tool)?;
            // The existing update action resolves Temurin releases. A different managed
            // distribution can add versions through its picker until it has a matching update feed.
            views.retain(|view| {
                !view.installation.managed
                    || view
                        .installation
                        .root
                        .file_name()
                        .and_then(|name| name.to_str())
                        .is_some_and(|name| temurin.accepts_release(&temurin.token(name)))
            });
        }
        let remote = self.remote_versions(tool)?;
        Ok(update_candidates(tool, &views, &remote))
    }

    /// Installs the newer release beside the old one and returns the plan to switch to it.
    pub fn update(&self, tool: ToolKind, version: &str) -> Result<UpdateResult, WhichcraftError> {
        let _guard = INSTALLATION_WRITE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let manager = self.installing_manager()?;
        let result = install_and_plan(
            &self.env,
            &*self.machine,
            &*self.ids,
            tool,
            version,
            |tool, version| manager.install(&ManagedToolRef::integrated(tool)?, version),
        );
        self.catalogs.invalidate();
        result
    }

    // --- profiles ---

    pub fn profiles(&self) -> Result<Vec<ToolProfile>, WhichcraftError> {
        self.store.profiles()
    }

    pub fn save_profiles(&self, profiles: &[ToolProfile]) -> Result<(), WhichcraftError> {
        self.store.save_profiles(profiles)
    }

    pub fn profile_status(
        &self,
        profile: &ToolProfile,
    ) -> Result<ProfileMatchStatus, WhichcraftError> {
        let catalog = self.catalogs.load()?;
        profile_status(&self.env, &*self.store, &*self.machine, &*catalog, profile)
    }

    pub fn plan_profile(&self, profile: &ToolProfile) -> Result<ToolApplyPlan, WhichcraftError> {
        let catalog = self.catalogs.load()?;
        plan_profile_apply(
            &self.env,
            &*self.store,
            &*self.machine,
            &*catalog,
            profile,
            &*self.ids,
        )
    }

    /// The unavailable pins of a profile and what Whichcraft would install for each (F-3).
    pub fn profile_missing(
        &self,
        profile: &ToolProfile,
    ) -> Result<Vec<MissingPin>, WhichcraftError> {
        let status = self.profile_status(profile)?;
        if status.unavailable.is_empty() {
            return Ok(Vec::new());
        }
        let manager = self.tool_manager()?;
        missing_pins(
            &status.unavailable,
            |tool| manager.list_remote(tool),
            |tool, version| manager.download_size(tool, version).ok().flatten(),
        )
    }

    /// Installs every missing pin; the caller then plans and applies the profile as usual.
    pub fn install_missing(&self, profile: &ToolProfile) -> Result<(), WhichcraftError> {
        let _guard = INSTALLATION_WRITE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let missing = self.profile_missing(profile)?;
        let not_installable: Vec<String> = missing
            .iter()
            .filter(|m| m.install_version.is_none())
            .map(|m| format!("{:?} {} {}", m.pin.tool, m.pin.vendor, m.pin.version))
            .collect();
        if !not_installable.is_empty() {
            return Err(WhichcraftError::InvalidInput(format!(
                "Whichcraft cannot install: {}",
                not_installable.join(", ")
            )));
        }
        let manager = self.installing_manager()?;
        let result = missing.iter().try_for_each(|m| {
            let tool = tool_ref_for_pin(&m.pin).ok_or_else(|| {
                WhichcraftError::InvalidInput("Profile release is unavailable".into())
            })?;
            manager
                .install(&tool, m.install_version.as_deref().unwrap_or_default())
                .map(|_| ())
        });
        self.catalogs.invalidate();
        result
    }

    /// Names of the profiles that use this installation, offered for repointing when it is updated (F-5).
    pub fn profiles_using(
        &self,
        installation: &ToolInstallation,
    ) -> Result<Vec<String>, WhichcraftError> {
        Ok(profiles_using(&self.store.profiles()?, installation))
    }

    /// Points the profiles that use `from` at `to` (F-5); returns the names that changed.
    pub fn repoint_profiles(
        &self,
        from: &ToolInstallation,
        to: &ToolInstallation,
    ) -> Result<Vec<String>, WhichcraftError> {
        let mut profiles = self.store.profiles()?;
        let changed = repoint_profiles(&mut profiles, from, to);
        if !changed.is_empty() {
            self.store.save_profiles(&profiles)?;
        }
        Ok(changed)
    }

    // --- read-only SDK inventory ---

    pub fn python_supplemental(&self) -> Result<PythonSupplementalView, WhichcraftError> {
        python_supplemental(&*self.sdk)
    }

    pub fn android_inventory(&self) -> Result<AndroidInventory, WhichcraftError> {
        let local = self.machine.env_var("LOCALAPPDATA").map(PathBuf::from);
        android_inventory(&self.env, &*self.machine, local.as_deref())
    }

    pub fn msvc_inventory(&self) -> MsvcInventory {
        msvc_inventory(&*self.machine, &*self.sdk)
    }

    /// The known tools a new process would find on PATH; listed only.
    pub fn known_tools(&self) -> Result<Vec<KnownToolView>, WhichcraftError> {
        find_known_tools(&self.env, &*self.machine)
    }

    /// The version of every copy `known_tools` lists. Slower, because it runs the tools.
    pub fn known_tool_versions(&self) -> Result<Vec<CopyVersion>, WhichcraftError> {
        read_known_tool_versions(&self.env, &*self.machine, &*self.processes)
    }

    /// What manages every copy `known_tools` lists. Slower, because it reads the uninstall entries.
    pub fn known_tool_managers(&self) -> Result<Vec<CopyManager>, WhichcraftError> {
        find_known_tool_managers(
            &self.env,
            &*self.machine,
            &self.processes.fresh_environment()?,
            &*self.catalogs.load()?,
            self.store.settings()?.all_install_stores(),
        )
    }

    // --- uninstalling ---

    /// Everything the uninstall dialog shows before the user confirms: method, usage, replacement.
    pub fn plan_uninstall(
        &self,
        tool: ToolKind,
        root: &Path,
    ) -> Result<UninstallPlan, WhichcraftError> {
        // How an installation is removed comes from its uninstall entry, so never decide from a reused one.
        self.catalogs.invalidate();
        let views = self.list_tools(tool)?;
        let view = views
            .iter()
            .find(|v| v.installation.root == root)
            .ok_or_else(|| {
                WhichcraftError::InvalidInput(format!("unknown {tool:?} root: {}", root.display()))
            })?;
        let catalog = self.catalogs.load()?;
        let entry = owning_entry(&*catalog, tool, root)?;
        let settings = self.store.settings()?;
        // Only a plain folder (no registered uninstaller) needs every other tool's roots for Q26.
        let mut other_tool_roots = Vec::new();
        if entry.is_none() {
            for other in ALL_TOOLS.into_iter().filter(|t| *t != tool) {
                other_tool_roots.extend(self.roots_of(&*catalog, other)?);
            }
        }
        plan_uninstall(
            PlanInputs {
                machine: &*self.machine,
                view,
                all: &views,
                catalog: entry,
                stores: &settings.all_install_stores(),
                scan_roots: &settings.scan_roots,
                protected: &protected_folders(&*self.machine),
                profiles: &self.store.profiles()?,
                other_tool_roots: &other_tool_roots,
            },
            &*self.usage,
        )
    }

    /// Plans again from the installation itself (the program to run never comes from the UI),
    /// switches to `replacement` first when the installation is selected or effective, then
    /// removes it.
    pub fn uninstall(
        &self,
        tool: ToolKind,
        root: &Path,
        replacement: Option<&ToolApplyPlan>,
    ) -> Result<UninstallOutcome, WhichcraftError> {
        let _guard = INSTALLATION_WRITE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let plan = self.plan_uninstall(tool, root)?;
        let outcome = uninstall(
            &plan,
            replacement,
            &UninstallPorts {
                backend: &self.env,
                store: &*self.store,
                ids: &*self.ids,
                machine: &*self.machine,
                elevator: &*self.elevator,
                usage: &*self.usage,
                uninstaller: &*self.uninstaller,
            },
        );
        self.catalogs.invalidate();
        let mut outcome = outcome?;
        if let UninstallOutcome::Incomplete {
            remaining,
            leftover,
        } = &mut outcome
        {
            // The removal is already recorded, so failing to decide this only drops the offer.
            if matches!(plan.method, UninstallMethod::Uninstaller { .. }) {
                *leftover = self.judge_leftover(tool, remaining).ok();
            }
        }
        Ok(outcome)
    }

    fn roots_of(
        &self,
        catalog: &dyn InstallerCatalog,
        tool: ToolKind,
    ) -> Result<Vec<PathBuf>, WhichcraftError> {
        let list =
            list_tool_installations(&self.env, &*self.store, &*self.machine, catalog, tool, None)?;
        Ok(list.into_iter().map(|v| v.installation.root).collect())
    }

    /// Applies the plain-folder conditions (Q26) to a folder an uninstaller left behind (R-5).
    fn judge_leftover(
        &self,
        tool: ToolKind,
        root: &Path,
    ) -> Result<LeftoverFolder, WhichcraftError> {
        let refused = |reason: String, retry: bool| Ok(LeftoverFolder::Refused { reason, retry });
        let catalog = self.catalogs.load()?;
        // While its uninstall entry is there it is not a plain folder: some uninstallers carry on
        // from a copy of themselves after the first process ends.
        if let Some(entry) = owning_entry(&*catalog, tool, root)? {
            return refused(
                format!(
                    "{} is still registered as installed; finish its uninstaller, then try again",
                    entry.display_name
                ),
                true,
            );
        }
        // It was switched away from before the uninstaller ran, but may have been switched back.
        let views = self.list_tools(tool)?;
        if views
            .iter()
            .any(|v| paths_equal(&v.installation.root, root) && (v.effective || v.selected))
        {
            return refused(
                "it is selected or on PATH again; switch to another installation first".into(),
                true,
            );
        }
        let mut roots: Vec<PathBuf> = views.into_iter().map(|v| v.installation.root).collect();
        for other in ALL_TOOLS.into_iter().filter(|t| *t != tool) {
            roots.extend(self.roots_of(&*catalog, other)?);
        }
        if let Some(reason) = folder_refusal(
            &*self.machine,
            tool,
            root,
            &self.store.settings()?.scan_roots,
            &roots,
            &protected_folders(&*self.machine),
        ) {
            return refused(reason, false);
        }
        if let Some(reason) = in_use_reason(&self.usage.probe(tool, root)?) {
            return refused(reason, true);
        }
        Ok(LeftoverFolder::Recyclable)
    }

    /// Moves a folder an uninstaller left behind to the Recycle Bin, after checking every
    /// condition again. Only a folder whose last recorded uninstall left it behind is accepted.
    /// Whatever stops it is reported as the folder still being there, so the UI keeps offering
    /// to open it.
    pub fn recycle_leftover(
        &self,
        tool: ToolKind,
        root: &Path,
    ) -> Result<UninstallOutcome, WhichcraftError> {
        let _guard = INSTALLATION_WRITE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let still_there = |leftover| {
            Ok(UninstallOutcome::Incomplete {
                remaining: root.to_path_buf(),
                leftover: Some(leftover),
            })
        };
        let Some(installation) = leftover_installation(&*self.store, tool, root)? else {
            return Ok(UninstallOutcome::Blocked {
                reason: "no uninstaller left this folder behind".into(),
            });
        };
        // Its uninstaller, or the user, may have finished the job in the meantime.
        if result_on_disk(&*self.machine, root) == UninstallOutcome::Removed {
            return Ok(UninstallOutcome::Removed);
        }
        self.catalogs.invalidate();
        let judged = self.judge_leftover(tool, root)?;
        if judged != LeftoverFolder::Recyclable {
            return still_there(judged);
        }
        let now = self.machine.probe(tool, root, false);
        if !now.is_some_and(|now| {
            now.version == installation.version && now.vendor == installation.vendor
        }) {
            return still_there(LeftoverFolder::Refused {
                reason: "a different installation is in this folder now".into(),
                retry: false,
            });
        }
        let outcome = recycle_leftover(
            installation,
            &*self.store,
            &*self.ids,
            &*self.machine,
            &*self.uninstaller,
        );
        self.catalogs.invalidate();
        let reason = match outcome {
            Ok(UninstallOutcome::Incomplete { .. }) => "part of it could not be moved".into(),
            Ok(outcome) => return Ok(outcome),
            Err(WhichcraftError::InvalidInput(message)) => message,
            Err(error) => error.to_string(),
        };
        still_there(LeftoverFolder::Refused {
            reason,
            retry: true,
        })
    }

    pub fn unfinished_uninstalls(&self) -> Result<Vec<UninstallRecord>, WhichcraftError> {
        unfinished_uninstalls(&*self.store)
    }

    pub fn dismiss_unfinished_uninstall(&self, id: &str) -> Result<(), WhichcraftError> {
        dismiss_unfinished_uninstall(&*self.store, &*self.machine, &*self.ids, id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saving_settings_without_store_history_keeps_it() {
        let mut current = WhichcraftSettings {
            install_store: r"C:\a".into(),
            ..Default::default()
        };
        current.switch_install_store(r"C:\b".into());
        let incoming = WhichcraftSettings {
            install_store: r"C:\b".into(),
            ..Default::default()
        };
        let merged = merge_settings(current, incoming);
        assert_eq!(
            merged.all_install_stores(),
            vec![PathBuf::from(r"C:\b"), PathBuf::from(r"C:\a")]
        );
    }

    #[test]
    fn saving_a_new_store_keeps_the_old_one_listed() {
        let current = WhichcraftSettings {
            install_store: r"C:\a".into(),
            ..Default::default()
        };
        let incoming = WhichcraftSettings {
            install_store: r"D:\tools".into(),
            ..Default::default()
        };
        let merged = merge_settings(current, incoming);
        assert_eq!(merged.install_store, PathBuf::from(r"D:\tools"));
        assert_eq!(merged.previous_install_stores, vec![PathBuf::from(r"C:\a")]);
    }

    #[test]
    fn a_confirmed_install_folder_stays_confirmed() {
        let current = WhichcraftSettings {
            install_store_confirmed: true,
            ..Default::default()
        };
        assert!(merge_settings(current, WhichcraftSettings::default()).install_store_confirmed);
        let confirming = WhichcraftSettings {
            install_store_confirmed: true,
            ..Default::default()
        };
        assert!(merge_settings(WhichcraftSettings::default(), confirming).install_store_confirmed);
    }
}
