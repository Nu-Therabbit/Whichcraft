//! Where Whichcraft keeps the tools it installs inside an install store (ADR-0002).

use std::path::{Path, PathBuf};

use super::managed_tool::ManagedToolRef;

/// Where mise puts one tool's versions inside an install store, e.g. `<store>\_mise\data\installs\node`.
pub fn mise_installs_dir(install_store: &Path, tool: &ManagedToolRef) -> Option<PathBuf> {
    let name = tool.install_directory()?;
    Some(mise_install_base(install_store).join(name))
}

/// The file mise keeps while it installs into `install_root`, and leaves there when it is cut off.
pub fn mise_incomplete_marker(
    install_store: &Path,
    tool: &ManagedToolRef,
    install_root: &Path,
) -> Option<PathBuf> {
    Some(
        install_store
            .join("_mise")
            .join("state")
            .join("incomplete-installs")
            .join(tool.install_directory()?)
            .join(install_root.file_name()?)
            .join("incomplete"),
    )
}

pub fn mise_install_base(install_store: &Path) -> PathBuf {
    install_store.join("_mise").join("data").join("installs")
}
