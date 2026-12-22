use std::path::{Component, Path};
use std::sync::Mutex;

use crate::env_store::EnvBackend;
use crate::error::WhichcraftError;
use crate::whichcraft::domain::catalog::{
    CatalogInstallRequest, CatalogInstallResult, CatalogTool, CatalogVersion, ManagedInstallation,
};
use crate::whichcraft::domain::managed_tool::ManagedToolRef;
use crate::whichcraft::domain::store_layout::{mise_install_base, mise_installs_dir};
use crate::whichcraft::domain::uninstall::{
    UninstallMethod, UninstallOutcome, UninstallRecord, UninstallTarget,
};
use crate::whichcraft::domain::versions::estimated_disk_bytes;
use crate::whichcraft::ports::machine::Machine;
use crate::whichcraft::ports::tool_manager::ToolManager;

use super::app::{App, DownloadSize};
use super::uninstall::journal_uninstall;

pub(super) static INSTALLATION_WRITE: Mutex<()> = Mutex::new(());

fn owned_root(machine: &dyn Machine, store: &Path, root: &Path) -> bool {
    let installs = mise_install_base(store);
    if root == installs || !root.starts_with(&installs) || !machine.is_dir(root) {
        return false;
    }
    let Ok(relative) = root.strip_prefix(store) else {
        return false;
    };
    let mut path = store.to_path_buf();
    if machine.is_reparse_point(&path) {
        return false;
    }
    for component in relative.components() {
        let Component::Normal(component) = component else {
            return false;
        };
        path.push(component);
        if machine.is_reparse_point(&path) {
            return false;
        }
    }
    let Some(installs) = machine.resolve_path(&installs) else {
        return false;
    };
    machine
        .resolve_path(root)
        .is_some_and(|path| path != installs && path.starts_with(installs))
}

fn matching_installation<'a>(
    entries: &'a [ManagedInstallation],
    token: &str,
) -> Result<Option<&'a ManagedInstallation>, WhichcraftError> {
    let mut matches = entries.iter().filter(|entry| entry.version == token);
    let found = matches.next();
    if matches.next().is_some() {
        return Err(WhichcraftError::InvalidInput(
            "Managed installation is ambiguous".into(),
        ));
    }
    Ok(found)
}

impl<B: EnvBackend> App<B> {
    pub fn catalog_latest(
        &self,
    ) -> Result<std::collections::HashMap<String, String>, WhichcraftError> {
        self.tools.registry_latest()
    }

    pub fn download_catalog_engine(&self) -> Result<(), WhichcraftError> {
        self.installer_lifecycle.download_mise()
    }

    pub fn catalog(&self) -> Result<Option<Vec<CatalogTool>>, WhichcraftError> {
        let store = self.store.settings()?.install_store;
        match self.tools.for_present(&store).registry() {
            Ok(rows) => Ok(Some(rows.into_iter().map(CatalogTool::from).collect())),
            Err(WhichcraftError::PinnedMiseUnavailable) => Ok(None),
            Err(error) => Err(error),
        }
    }

    fn resolve_catalog_tool(
        manager: &dyn ToolManager,
        short: &str,
        distribution: Option<&str>,
    ) -> Result<ManagedToolRef, WhichcraftError> {
        let descriptor = manager
            .registry()?
            .into_iter()
            .find(|entry| entry.short == short)
            .map(CatalogTool::from)
            .ok_or_else(|| {
                WhichcraftError::InvalidInput("Catalog tool is not in the pinned registry".into())
            })?;
        let mut tool = descriptor
            .tool_ref
            .ok_or_else(|| WhichcraftError::InvalidInput("Catalog tool is unavailable".into()))?;
        if let Some(distribution) = distribution {
            if !descriptor.distributions.contains(&distribution) {
                return Err(WhichcraftError::InvalidInput(
                    "Distribution is not qualified".into(),
                ));
            }
            tool.distribution = Some(distribution.into());
        }
        Ok(tool)
    }

    pub fn catalog_versions(
        &self,
        short: &str,
        distribution: Option<&str>,
    ) -> Result<Vec<CatalogVersion>, WhichcraftError> {
        let store = self.store.settings()?.install_store;
        let manager = self.tools.for_present(&store);
        let tool = Self::resolve_catalog_tool(&*manager, short, distribution)?;
        let installed = manager.installed(&tool, &store)?;
        manager
            .list_remote(&tool)?
            .into_iter()
            .map(|remote| {
                let token = tool.token(&remote.version).into_owned();
                let installed_root = matching_installation(&installed, &token)?
                    .filter(|entry| owned_root(&*self.machine, &store, &entry.root))
                    .map(|entry| entry.root.clone());
                Ok(CatalogVersion {
                    version: token.clone(),
                    token,
                    installed_root,
                })
            })
            .collect()
    }

    pub fn catalog_size(
        &self,
        short: &str,
        distribution: Option<&str>,
        version: &str,
    ) -> Result<DownloadSize, WhichcraftError> {
        let store = self.store.settings()?.install_store;
        let manager = self.tools.for_present(&store);
        let tool = Self::resolve_catalog_tool(&*manager, short, distribution)?;
        if !tool.accepts_release(version) {
            return Err(WhichcraftError::InvalidInput(
                "Release is not in the selected distribution".into(),
            ));
        }
        let download_bytes = manager.download_size(&tool, version)?;
        let disk_bytes = download_bytes.and_then(|bytes| {
            tool.integrated_kind()
                .and_then(|kind| estimated_disk_bytes(kind, bytes))
        });
        Ok(DownloadSize {
            download_bytes,
            disk_bytes,
        })
    }

    pub fn install_catalog(
        &self,
        request: &CatalogInstallRequest,
    ) -> Result<CatalogInstallResult, WhichcraftError> {
        let _guard = INSTALLATION_WRITE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let settings = self.store.settings()?;
        let store = settings.install_store;
        if !settings.install_store_confirmed || store != request.store {
            return Err(WhichcraftError::InvalidInput(
                "Confirm the current Install Store before installing".into(),
            ));
        }
        let installs = mise_install_base(&store);
        if installs
            .ancestors()
            .take_while(|path| path.starts_with(&store))
            .any(|path| self.machine.is_reparse_point(path))
        {
            return Err(WhichcraftError::InvalidInput(
                "The Install Store contains a junction or symbolic link".into(),
            ));
        }
        let manager = self.tools.for_present(&store);
        let tool =
            Self::resolve_catalog_tool(&*manager, &request.short, request.distribution.as_deref())?;
        let version = &request.version;
        if !tool.accepts_release(version) {
            return Err(WhichcraftError::InvalidInput(
                "Release is not in the selected distribution".into(),
            ));
        }
        let tool_dir = mise_installs_dir(&store, &tool).ok_or_else(|| {
            WhichcraftError::InvalidInput("The backend has no qualified install directory".into())
        })?;
        let target = tool_dir.join(version);
        if !manager
            .list_remote(&tool)?
            .iter()
            .any(|release| tool.token(&release.version) == version.as_str())
        {
            return Err(WhichcraftError::InvalidInput(
                "Release is not available for the selected tool and distribution".into(),
            ));
        }
        if let Some(entry) = matching_installation(&manager.installed(&tool, &store)?, version)? {
            if owned_root(&*self.machine, &store, &entry.root) {
                return Ok(CatalogInstallResult::AlreadyInstalled {
                    root: entry.root.clone(),
                });
            }
            return Err(WhichcraftError::InvalidInput(
                "Existing installation has an unverified root".into(),
            ));
        }
        if target
            .ancestors()
            .take_while(|path| path.starts_with(&store))
            .any(|path| self.machine.is_reparse_point(path))
        {
            return Err(WhichcraftError::InvalidInput(
                "The installation target is a junction or symbolic link".into(),
            ));
        }
        let result = manager.install(&tool, version);
        self.catalogs.invalidate();
        match result {
            Ok(root) if owned_root(&*self.machine, &store, &root) => {
                Ok(CatalogInstallResult::Installed { root })
            }
            Ok(_) => Err(WhichcraftError::InvalidInput(
                "Installed release has an unverified root".into(),
            )),
            Err(WhichcraftError::MiseInstall { reason, message }) => {
                Ok(CatalogInstallResult::Failed { reason, message })
            }
            Err(error) => Err(error),
        }
    }

    pub fn other_tools(&self) -> Result<Option<Vec<ManagedInstallation>>, WhichcraftError> {
        let mise = self.mise_status()?;
        if !mise.present && mise.old_versions.is_empty() {
            return Ok(None);
        }
        let mut inventory = Vec::new();
        for store in self.store.settings()?.all_install_stores() {
            if !self.machine.is_dir(&mise_install_base(&store)) {
                continue;
            }
            match self.tools.for_maintenance(&store).inventory(&store) {
                Ok(rows) => inventory.extend(
                    rows.into_iter()
                        .filter(|entry| owned_root(&*self.machine, &store, &entry.root)),
                ),
                Err(WhichcraftError::PinnedMiseUnavailable) => return Ok(None),
                Err(error) => return Err(error),
            }
        }
        Ok(Some(inventory))
    }

    pub fn uninstall_catalog(
        &self,
        requested: &ManagedInstallation,
    ) -> Result<UninstallOutcome, WhichcraftError> {
        let _guard = INSTALLATION_WRITE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let store = &requested.store;
        if !self.store.settings()?.all_install_stores().contains(store)
            || !owned_root(&*self.machine, store, &requested.root)
        {
            return Ok(UninstallOutcome::Blocked {
                reason: "The installation is no longer owned by this Install Store".into(),
            });
        }
        let manager = self.tools.for_maintenance(store);
        let exact = manager.inventory(store).map(|rows| {
            let mut candidates = rows.iter().filter(|entry| {
                entry.tool_ref == requested.tool_ref && entry.version == requested.version
            });
            candidates.next() == Some(requested) && candidates.next().is_none()
        });
        if !matches!(exact, Ok(true)) {
            return Ok(UninstallOutcome::Blocked { reason: "The target could not be verified. Download the pinned mise and review the installation again.".into() });
        }
        let record = UninstallRecord {
            id: self.ids.new_uninstall_id(),
            started_at: self.ids.now_rfc3339(),
            finished_at: None,
            installation: UninstallTarget::Additional(requested.clone()),
            method: UninstallMethod::Managed {
                store: store.clone(),
                mise_version: requested.version.clone(),
                tool_ref: Some(requested.tool_ref.clone()),
            },
            switch_plan_id: None,
            outcome: None,
            error: None,
        };
        journal_uninstall(&*self.store, &*self.ids, record, || {
            manager.uninstall(&requested.tool_ref, &requested.version)?;
            if self.machine.is_dir(&requested.root)
                || self.machine.is_file(&requested.root)
                || self.machine.is_reparse_point(&requested.root)
            {
                return Ok(UninstallOutcome::Incomplete {
                    remaining: requested.root.clone(),
                    leftover: None,
                });
            }
            Ok(UninstallOutcome::Removed)
        })
    }
}
