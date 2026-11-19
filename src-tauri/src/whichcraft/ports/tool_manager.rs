use std::collections::HashMap;

use crate::error::WhichcraftError;
use crate::whichcraft::domain::catalog::{ManagedInstallation, RegistryEntry};
use crate::whichcraft::domain::managed_tool::ManagedToolRef;
use crate::whichcraft::domain::versions::RemoteVersion;

pub trait ToolManager: Send + Sync {
    /// Installs `version` into the install store and returns the installation's root.
    fn install(
        &self,
        tool: &ManagedToolRef,
        version: &str,
    ) -> Result<std::path::PathBuf, WhichcraftError>;
    /// Removes one installed version; `version` may be spelled the way the installer stored it.
    fn uninstall(&self, tool: &ManagedToolRef, version: &str) -> Result<(), WhichcraftError>;
    /// The download for `version` in bytes, or `None` when it cannot be known before installing.
    fn download_size(
        &self,
        tool: &ManagedToolRef,
        version: &str,
    ) -> Result<Option<u64>, WhichcraftError>;
    fn list_remote(&self, tool: &ManagedToolRef) -> Result<Vec<RemoteVersion>, WhichcraftError>;
    fn registry(&self) -> Result<Vec<RegistryEntry>, WhichcraftError>;
    fn inventory(
        &self,
        store: &std::path::Path,
    ) -> Result<Vec<ManagedInstallation>, WhichcraftError>;
    fn installed(
        &self,
        tool: &ManagedToolRef,
        store: &std::path::Path,
    ) -> Result<Vec<ManagedInstallation>, WhichcraftError>;
}

/// The installer for one install store; which store depends on the settings at the time.
pub trait ToolManagers: Send + Sync {
    fn registry_latest(&self) -> Result<HashMap<String, String>, WhichcraftError>;
    fn for_store(&self, install_store: &std::path::Path) -> Box<dyn ToolManager>;
    fn for_present(&self, install_store: &std::path::Path) -> Box<dyn ToolManager>;
    fn for_maintenance(&self, install_store: &std::path::Path) -> Box<dyn ToolManager>;
}
