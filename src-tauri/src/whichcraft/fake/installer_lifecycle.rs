use std::sync::Mutex;

use crate::error::WhichcraftError;
use crate::whichcraft::ports::installer_lifecycle::{InstallerLifecycle, MiseStatus};

pub struct FakeInstallerLifecycle {
    pub status: Mutex<Result<MiseStatus, WhichcraftError>>,
    pub prepare: Mutex<Result<bool, WhichcraftError>>,
}

impl FakeInstallerLifecycle {
    pub fn ready(version: &str) -> Self {
        Self {
            status: Mutex::new(Ok(MiseStatus {
                version: version.into(),
                present: true,
                download_bytes: 0,
                old_versions: vec![],
                fetching: false,
            })),
            prepare: Mutex::new(Ok(false)),
        }
    }

    pub fn needs_download(version: &str, bytes: u64) -> Self {
        Self {
            status: Mutex::new(Ok(MiseStatus {
                version: version.into(),
                present: false,
                download_bytes: bytes,
                old_versions: vec![],
                fetching: false,
            })),
            prepare: Mutex::new(Ok(true)),
        }
    }

    pub fn offline() -> Self {
        Self {
            status: Mutex::new(Err(WhichcraftError::InvalidInput("offline".into()))),
            prepare: Mutex::new(Err(WhichcraftError::InvalidInput("offline".into()))),
        }
    }

    /// Status is readable, but preparation fails (for example a bad download or checksum).
    pub fn prepare_fails(version: &str) -> Self {
        Self {
            status: Mutex::new(Ok(MiseStatus {
                version: version.into(),
                present: false,
                download_bytes: 230_000_000,
                old_versions: vec!["2025.2.0".into()],
                fetching: false,
            })),
            prepare: Mutex::new(Err(WhichcraftError::InvalidInput(
                "checksum mismatch".into(),
            ))),
        }
    }
}

impl InstallerLifecycle for FakeInstallerLifecycle {
    fn download_mise(&self) -> Result<(), WhichcraftError> {
        self.prepare_mise().map(|_| ())
    }
    fn mise_status(&self) -> Result<MiseStatus, WhichcraftError> {
        match &*self.status.lock().unwrap() {
            Ok(s) => Ok(s.clone()),
            Err(e) => Err(WhichcraftError::InvalidInput(e.to_string())),
        }
    }

    fn prepare_mise(&self) -> Result<bool, WhichcraftError> {
        match &*self.prepare.lock().unwrap() {
            Ok(b) => Ok(*b),
            Err(e) => Err(WhichcraftError::InvalidInput(e.to_string())),
        }
    }
}
