//! Where Whichcraft keeps the tools it installs inside an install store (ADR-0002).

use std::path::{Path, PathBuf};

use super::managed_tool::ManagedToolRef;

/// Where mise puts one tool's versions inside an install store, e.g. `<store>\_mise\data\installs\node`.
pub fn mise_installs_dir(install_store: &Path, tool: &ManagedToolRef) -> Option<PathBuf> {
    let name = tool.install_directory()?;
    Some(mise_install_base(install_store).join(name))
}

pub fn mise_install_base(install_store: &Path) -> PathBuf {
    install_store.join("_mise").join("data").join("installs")
}
