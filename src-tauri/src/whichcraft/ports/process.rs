use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::error::WhichcraftError;

/// A process to start: program, arguments, the complete environment it gets, and its folder.
#[derive(Debug, Clone, PartialEq)]
pub struct ProcessSpec {
    pub program: String,
    pub args: Vec<String>,
    /// The whole environment; nothing is inherited from this app.
    pub env: HashMap<String, String>,
    pub cwd: PathBuf,
}

pub trait ProcessRunner: Send + Sync {
    /// Starts a visible process and returns without waiting.
    fn spawn(&self, spec: &ProcessSpec) -> Result<(), WhichcraftError>;
    /// Runs a hidden process to completion and returns its stdout.
    fn output(&self, spec: &ProcessSpec) -> Result<String, WhichcraftError>;
    /// Like `output`, but fails when the process reports an error or is not done within `limit`.
    /// The process has ended by the time this returns, and what it started is being ended. The one
    /// exception is a process that is done before it can be tied to its children.
    fn output_within(&self, spec: &ProcessSpec, limit: Duration)
        -> Result<String, WhichcraftError>;
    /// A folder of the app with nothing in it, so no project's files affect what runs there.
    fn empty_folder(&self) -> Result<PathBuf, WhichcraftError>;
    /// The environment Windows builds from the registry for a process started now; the app's own
    /// copy goes stale after an apply.
    fn fresh_environment(&self) -> Result<HashMap<String, String>, WhichcraftError>;
    /// Shows a folder in Explorer.
    fn open_folder(&self, folder: &Path) -> Result<(), WhichcraftError>;
}
