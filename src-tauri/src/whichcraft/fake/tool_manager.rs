use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use super::FakeMachine;
use crate::error::WhichcraftError;
use crate::whichcraft::domain::catalog::{ManagedInstallation, RegistryEntry};
use crate::whichcraft::domain::managed_tool::ManagedToolRef;
use crate::whichcraft::domain::store_layout::mise_installs_dir;
use crate::whichcraft::domain::versions::RemoteVersion;
use crate::whichcraft::domain::{ToolInstallation, ToolKind};
use crate::whichcraft::ports::tool_manager::{ToolManager, ToolManagers};

/// An installer that "downloads" into a `FakeMachine`, so what it installs is found afterwards.
#[derive(Default)]
pub struct FakeTools {
    pub machine: Arc<FakeMachine>,
    pub remote: Mutex<HashMap<ToolKind, Vec<String>>>,
    pub download_bytes: Mutex<HashMap<String, u64>>,
    /// (store, tool, version) of every install.
    pub installed: Mutex<Vec<(PathBuf, ToolKind, String)>>,
    pub registry_entries: Mutex<Vec<RegistryEntry>>,
    pub generic_remote: Mutex<HashMap<String, Vec<String>>>,
    pub generic_installed: Mutex<Vec<ManagedInstallation>>,
    /// Uninstalls report success but leave the folder behind, like an interrupted removal.
    pub keep_on_uninstall: Mutex<bool>,
    /// Installs fail before anything lands on disk, like a dropped connection.
    pub fail_install: Mutex<bool>,
    /// No verified mise can list the store, like an offline machine with no matching older mise.
    pub inventory_unavailable: Mutex<bool>,
}

impl FakeTools {
    pub fn with_machine(machine: Arc<FakeMachine>) -> Arc<Self> {
        Arc::new(Self {
            machine,
            ..Default::default()
        })
    }

    pub fn offer(&self, tool: ToolKind, versions: &[&str]) {
        self.remote
            .lock()
            .unwrap()
            .insert(tool, versions.iter().map(|v| v.to_string()).collect());
    }
}

pub struct FakeToolManagers(pub Arc<FakeTools>);

impl ToolManagers for FakeToolManagers {
    fn registry_latest(&self) -> Result<HashMap<String, String>, WhichcraftError> {
        Ok(HashMap::new())
    }

    fn for_store(&self, install_store: &Path) -> Box<dyn ToolManager> {
        Box::new(FakeToolManager {
            tools: self.0.clone(),
            store: install_store.to_path_buf(),
        })
    }
    fn for_present(&self, install_store: &Path) -> Box<dyn ToolManager> {
        self.for_store(install_store)
    }
    fn for_maintenance(&self, install_store: &Path) -> Box<dyn ToolManager> {
        self.for_store(install_store)
    }
}

struct FakeToolManager {
    tools: Arc<FakeTools>,
    store: PathBuf,
}

fn vendor(tool: ToolKind) -> &'static str {
    match tool {
        ToolKind::Java => "Eclipse Adoptium",
        ToolKind::Node => "Node.js",
        ToolKind::Python => "CPython",
        ToolKind::Go => "Go",
        ToolKind::Flutter => "Flutter",
        ToolKind::Git => "Git",
    }
}

impl ToolManager for FakeToolManager {
    fn registry(&self) -> Result<Vec<RegistryEntry>, WhichcraftError> {
        Ok(self.tools.registry_entries.lock().unwrap().clone())
    }

    fn inventory(&self, store: &Path) -> Result<Vec<ManagedInstallation>, WhichcraftError> {
        if *self.tools.inventory_unavailable.lock().unwrap() {
            return Err(WhichcraftError::PinnedMiseUnavailable);
        }
        Ok(self
            .tools
            .generic_installed
            .lock()
            .unwrap()
            .iter()
            .filter(|item| item.store == store)
            .cloned()
            .collect())
    }

    fn installed(
        &self,
        tool: &ManagedToolRef,
        store: &Path,
    ) -> Result<Vec<ManagedInstallation>, WhichcraftError> {
        Ok(self
            .inventory(store)?
            .into_iter()
            .filter(|item| item.tool_ref == *tool)
            .collect())
    }

    fn list_remote(&self, tool: &ManagedToolRef) -> Result<Vec<RemoteVersion>, WhichcraftError> {
        let versions = if let Some(kind) = tool.integrated_kind() {
            self.tools.remote.lock().unwrap().get(&kind).cloned()
        } else {
            self.tools
                .generic_remote
                .lock()
                .unwrap()
                .get(&tool.backend)
                .cloned()
        };
        Ok(versions
            .unwrap_or_default()
            .into_iter()
            .map(|version| RemoteVersion {
                version,
                download_bytes: None,
                install_bytes: None,
            })
            .collect())
    }

    fn install(&self, tool: &ManagedToolRef, version: &str) -> Result<PathBuf, WhichcraftError> {
        if *self.tools.fail_install.lock().unwrap() {
            return Err(WhichcraftError::MiseInstall {
                reason: crate::error::MiseInstallFailure::Network,
                message: "network unreachable".into(),
            });
        }
        if tool.integrated_kind().is_none() {
            let name = tool
                .backend
                .split_once(':')
                .map(|(_, name)| name)
                .unwrap_or(&tool.backend);
            let root = self
                .store
                .join("_mise")
                .join("data")
                .join("installs")
                .join(name)
                .join(version);
            self.tools.machine.add_directory(root.clone());
            self.tools
                .generic_installed
                .lock()
                .unwrap()
                .push(ManagedInstallation {
                    tool_ref: tool.clone(),
                    version: version.into(),
                    root: root.clone(),
                    store: self.store.clone(),
                });
            return Ok(root);
        }
        let dir = mise_installs_dir(&self.store, tool).ok_or_else(|| {
            WhichcraftError::InvalidInput(format!("{tool:?} cannot be installed"))
        })?;
        let tool = tool.integrated_kind().expect("integrated tool directory");
        let root = dir.join(version);
        let display = version
            .split('+')
            .next()
            .unwrap_or(version)
            .trim_end_matches("-stable")
            .to_string();
        self.tools.machine.add_install(ToolInstallation {
            tool,
            vendor: vendor(tool).into(),
            version: display,
            root: root.clone(),
            managed: true,
        });
        self.tools
            .installed
            .lock()
            .unwrap()
            .push((self.store.clone(), tool, version.into()));
        Ok(root)
    }

    fn uninstall(&self, tool: &ManagedToolRef, version: &str) -> Result<(), WhichcraftError> {
        if *self.tools.keep_on_uninstall.lock().unwrap() {
            return Ok(());
        }
        self.tools.generic_installed.lock().unwrap().retain(|item| {
            if item.tool_ref == *tool && item.version == version && item.store == self.store {
                self.tools.machine.remove_tree(&item.root);
                return false;
            }
            true
        });
        if let Some(dir) = mise_installs_dir(&self.store, tool) {
            self.tools.machine.remove_tree(&dir.join(version));
        }
        Ok(())
    }

    fn download_size(
        &self,
        _tool: &ManagedToolRef,
        version: &str,
    ) -> Result<Option<u64>, WhichcraftError> {
        Ok(self
            .tools
            .download_bytes
            .lock()
            .unwrap()
            .get(version)
            .copied())
    }
}
