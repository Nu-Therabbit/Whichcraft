use std::path::Path;

use crate::error::WhichcraftError;
use crate::whichcraft::domain::managed_tool::ManagedToolRef;

/// How a vendor uninstaller ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunOutcome {
    Finished,
    /// The user closed or cancelled the uninstaller (MSI exit code 1602).
    Cancelled,
    Failed(i32),
}

/// The ways Whichcraft removes an installation.
pub trait Uninstaller: Send + Sync {
    /// Runs a vendor uninstaller with its normal UI and waits for it (Q18).
    fn run_uninstaller(
        &self,
        program: &str,
        args: &[String],
    ) -> Result<RunOutcome, WhichcraftError>;
    /// Moves a folder to the Recycle Bin.
    fn recycle_folder(&self, folder: &Path) -> Result<(), WhichcraftError>;
    /// Removes a Whichcraft-managed installation with mise, in the store that holds it.
    fn uninstall_managed(
        &self,
        store: &Path,
        tool: &ManagedToolRef,
        mise_version: &str,
    ) -> Result<(), WhichcraftError>;
}
