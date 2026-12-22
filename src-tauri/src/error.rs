use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum WhichcraftError {
    #[error("Registry error: {0}")]
    Registry(#[from] std::io::Error),

    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("Snapshot error: {0}")]
    Snapshot(String),

    #[error("Invalid input: {0}")]
    InvalidInput(String),

    #[error("Could not access that account: {0}")]
    OtherUserAccount(String),

    #[error("Pinned mise is not downloaded")]
    PinnedMiseUnavailable,

    /// Fetching, checking or running mise failed; the message says which.
    #[error("{0}")]
    Mise(String),

    #[error("mise install failed: {message}")]
    MiseInstall {
        reason: MiseInstallFailure,
        message: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum MiseInstallFailure {
    Windows,
    Checksum,
    Network,
    Other,
}

// Tauri commands must return serializable errors
impl Serialize for WhichcraftError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}
