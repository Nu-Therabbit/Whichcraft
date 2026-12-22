use std::path::{Path, PathBuf};
use std::process::Stdio;

use sha2::{Digest, Sha256};

use crate::error::{MiseInstallFailure, WhichcraftError};
use crate::whichcraft::domain::catalog::{
    generic_inventory_ref, ManagedInstallation, RegistryEntry,
};
use crate::whichcraft::domain::managed_tool::ManagedToolRef;
use crate::whichcraft::domain::versions::RemoteVersion;
use crate::whichcraft::domain::ToolKind;
use crate::whichcraft::mise::pins::{self, MISE_VERSION};
use crate::whichcraft::ports::tool_manager::ToolManager;
use crate::whichcraft::tools::background::background_command;
use crate::whichcraft::tools::kill_on_exit::KillOnExit;

const FLUTTER_PLUGIN_NAME: &str = "vfox-jdx-vfox-flutter";
const FLUTTER_PLUGIN_URL: &str = "https://github.com/jdx/vfox-flutter";
/// A second caller waits out a clone in progress, because mise cannot load a half-cloned plugin.
static FLUTTER_PLUGIN_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Result of one mise invocation.
pub struct MiseOutput {
    pub success: bool,
    /// The exit code, when the process had one.
    pub code: Option<i32>,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

/// Runs the pinned mise against the app's own install store.
pub trait MiseRunner {
    fn run(&self, args: &[&str]) -> Result<MiseOutput, WhichcraftError>;
}

/// Spawns the pinned mise.exe with every mise dir pointed into the active install store.
pub struct ProcessMiseRunner {
    store: PathBuf,
    mode: RunnerMode,
}

enum RunnerMode {
    Download,
    Present,
    Maintenance,
}

impl ProcessMiseRunner {
    /// Runs against a given install store, current or earlier.
    pub fn for_store(install_store: &Path) -> Self {
        Self {
            store: install_store.join("_mise"),
            mode: RunnerMode::Download,
        }
    }

    /// Like `for_store`, but uses the mise an earlier Whichcraft pinned when the current pin is
    /// not downloaded yet, so removing works offline right after an app update.
    pub fn for_maintenance(install_store: &Path) -> Self {
        Self {
            mode: RunnerMode::Maintenance,
            ..Self::for_store(install_store)
        }
    }

    pub fn present_only(install_store: &Path) -> Self {
        Self {
            mode: RunnerMode::Present,
            ..Self::for_store(install_store)
        }
    }
}

impl MiseRunner for ProcessMiseRunner {
    fn run(&self, args: &[&str]) -> Result<MiseOutput, WhichcraftError> {
        let exe = match self.mode {
            RunnerMode::Download => ensure_mise()?,
            RunnerMode::Present => present_mise()?,
            RunnerMode::Maintenance => maintenance_mise()?,
        };
        std::fs::create_dir_all(&self.store)?;
        let failed = |e: std::io::Error| WhichcraftError::Mise(format!("Could not run mise: {e}"));
        let child = isolated_command(&exe, &self.store, std::env::vars_os().map(|(name, _)| name))
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(failed)?;
        let job = if ends_with_app(args) {
            // Without the job the install still works; it only outlives a closed app.
            KillOnExit::attach(&child)
                .inspect_err(|e| eprintln!("mise install is not tied to the app: {e}"))
                .ok()
        } else {
            None
        };
        let output = child.wait_with_output().map_err(failed)?;
        if let Some(job) = job {
            job.release();
        }
        Ok(MiseOutput {
            success: output.status.success(),
            code: output.status.code(),
            stdout: output.stdout,
            stderr: output.stderr,
        })
    }
}

/// Whether closing the app ends this command. An install must not carry on unseen. An uninstall may:
/// ending it halfway would leave a broken installation, as would ending a plugin's clone.
fn ends_with_app(args: &[&str]) -> bool {
    args.first() == Some(&"install")
}

/// A mise command that starts inside the store, drops every inherited `MISE_*` variable and then
/// applies `mise_env`, so nothing outside the store configures it.
fn isolated_command(
    exe: &Path,
    store: &Path,
    inherited: impl Iterator<Item = std::ffi::OsString>,
) -> std::process::Command {
    let mut cmd = background_command(exe);
    cmd.current_dir(store);
    for name in inherited {
        if name
            .to_string_lossy()
            .to_ascii_uppercase()
            .starts_with("MISE_")
        {
            cmd.env_remove(name);
        }
    }
    for (k, v) in mise_env(store) {
        cmd.env(k, v);
    }
    cmd
}

pub fn mise_env(store: &Path) -> Vec<(String, String)> {
    vec![
        (
            "MISE_DATA_DIR".into(),
            store.join("data").to_string_lossy().into_owned(),
        ),
        (
            "MISE_CACHE_DIR".into(),
            store.join("cache").to_string_lossy().into_owned(),
        ),
        (
            "MISE_STATE_DIR".into(),
            store.join("state").to_string_lossy().into_owned(),
        ),
        (
            "MISE_CONFIG_DIR".into(),
            store.join("config").to_string_lossy().into_owned(),
        ),
        (
            "MISE_GLOBAL_CONFIG_FILE".into(),
            store
                .join("config")
                .join("config.toml")
                .to_string_lossy()
                .into_owned(),
        ),
        (
            "MISE_SYSTEM_CONFIG_FILE".into(),
            store
                .join("config")
                .join("system.toml")
                .to_string_lossy()
                .into_owned(),
        ),
        (
            "MISE_CEILING_PATHS".into(),
            store.to_string_lossy().into_owned(),
        ),
    ]
}

pub struct MiseToolManager<R: MiseRunner> {
    runner: R,
}

/// The `ToolManagers` port: the pinned mise pointed at a given install store.
pub struct MiseToolManagers;

impl crate::whichcraft::ports::tool_manager::ToolManagers for MiseToolManagers {
    fn registry_latest(
        &self,
    ) -> Result<std::collections::HashMap<String, String>, WhichcraftError> {
        super::version_index::fetch_latest()
    }

    fn for_store(&self, install_store: &Path) -> Box<dyn ToolManager> {
        Box::new(MiseToolManager::with_runner(ProcessMiseRunner::for_store(
            install_store,
        )))
    }

    fn for_present(&self, install_store: &Path) -> Box<dyn ToolManager> {
        Box::new(MiseToolManager::with_runner(
            ProcessMiseRunner::present_only(install_store),
        ))
    }

    fn for_maintenance(&self, install_store: &Path) -> Box<dyn ToolManager> {
        Box::new(MiseToolManager::with_runner(
            ProcessMiseRunner::for_maintenance(install_store),
        ))
    }
}

impl<R: MiseRunner> MiseToolManager<R> {
    pub fn with_runner(runner: R) -> Self {
        Self { runner }
    }

    fn run_ok(&self, args: &[&str]) -> Result<Vec<u8>, WhichcraftError> {
        let output = self.runner.run(args)?;
        if !output.success {
            return Err(WhichcraftError::Mise(format!(
                "mise {} failed: {}",
                args.first().copied().unwrap_or(""),
                String::from_utf8_lossy(&output.stderr)
            )));
        }
        Ok(output.stdout)
    }

    pub fn install(
        &self,
        tool: &ManagedToolRef,
        version: &str,
    ) -> Result<PathBuf, WhichcraftError> {
        let token = tool.token(version);
        if !tool.accepts_release(&token) {
            return Err(WhichcraftError::InvalidInput(
                "Version does not belong to the selected distribution".into(),
            ));
        }
        if tool.integrated_kind() == Some(ToolKind::Flutter) {
            self.ensure_flutter_plugin()?;
        }
        let spec = format!("{}@{token}", tool.backend);
        let output = self.runner.run(&["install", &spec])?;
        if !output.success {
            // Leave nothing half-installed in the store for the inventory to pick up (I-8).
            let _ = self.runner.run(&["uninstall", &spec]);
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(WhichcraftError::MiseInstall {
                reason: install_failure(&stderr),
                message: install_failure_message(&stderr, output.code),
            });
        }
        self.install_path(tool, version)
    }

    /// Removes one installed version; `version` may be in mise's own form (the folder name).
    pub fn uninstall(&self, tool: &ManagedToolRef, version: &str) -> Result<(), WhichcraftError> {
        let spec = format!("{}@{}", tool.backend, tool.token(version));
        self.run_ok(&["uninstall", &spec]).map(|_| ())
    }

    pub fn install_path(
        &self,
        tool: &ManagedToolRef,
        version: &str,
    ) -> Result<PathBuf, WhichcraftError> {
        let wanted = tool.token(version);
        parse_ls(&self.run_ok(&["ls", "--json", &tool.backend])?)?
            .into_iter()
            .find(|entry| entry.version == wanted)
            .and_then(|entry| entry.install_path)
            .ok_or_else(|| {
                WhichcraftError::InvalidInput(format!("mise install path not found for {wanted}"))
            })
    }

    /// Installs the vfox-flutter plugin at the pinned commit, replacing any other ref. There is no
    /// auto-update to turn off: the pinned mise never updates plugins by itself (its
    /// `plugin_autoupdate_last_check_duration` setting is deprecated as never implemented), and
    /// this check runs before every Flutter install anyway (I-17).
    pub fn ensure_flutter_plugin(&self) -> Result<(), WhichcraftError> {
        let _clone = FLUTTER_PLUGIN_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let listing = self.run_ok(&["plugins", "ls", "--urls", "--refs"])?;
        match plugin_ref(&String::from_utf8_lossy(&listing), FLUTTER_PLUGIN_NAME) {
            Some(r) if pins::VFOX_FLUTTER_PLUGIN_SHA.starts_with(&r) => return Ok(()),
            Some(_) => {
                self.run_ok(&["plugins", "uninstall", FLUTTER_PLUGIN_NAME])?;
            }
            None => {}
        }
        // mise rejects abbreviated SHAs here, so the pin must be the full commit hash.
        let url = format!("{FLUTTER_PLUGIN_URL}#{}", pins::VFOX_FLUTTER_PLUGIN_SHA);
        self.run_ok(&["plugins", "install", FLUTTER_PLUGIN_NAME, &url])?;
        Ok(())
    }
}

/// What to tell the user about a failed install: mise's own output without its progress banner,
/// and, when mise ended without reporting an error (it was closed or crashed), that it did.
fn install_failure_message(stderr: &str, code: Option<i32>) -> String {
    let output = stderr
        .lines()
        .map(str::trim_end)
        .filter(|line| !line.trim().is_empty() && !line.contains("by @jdx"))
        .collect::<Vec<_>>()
        .join("\n");
    if output.contains("ERROR") {
        return output;
    }
    let code = code.map_or_else(|| "unknown".into(), |code| code.to_string());
    let stopped = format!(
        "mise stopped before the install finished and reported no error (exit code {code})"
    );
    if output.is_empty() {
        stopped
    } else {
        format!("{stopped}. Its last output:\n{output}")
    }
}

fn install_failure(stderr: &str) -> MiseInstallFailure {
    let message = stderr.to_ascii_lowercase();
    if [
        "unsupported env:",
        "no windows",
        "no asset",
        "asset not found",
    ]
    .iter()
    .any(|signal| message.contains(signal))
    {
        MiseInstallFailure::Windows
    } else if [
        "checksum mismatch",
        "checksum did not match",
        "missing checksum",
        "checksum is missing",
        "no checksum",
        "sha256 mismatch",
        "digest mismatch",
    ]
    .iter()
    .any(|signal| message.contains(signal))
    {
        MiseInstallFailure::Checksum
    } else if [
        "error sending request",
        "connection refused",
        "connect error",
        "timed out",
        "dns error",
        "network unreachable",
    ]
    .iter()
    .any(|signal| message.contains(signal))
    {
        MiseInstallFailure::Network
    } else {
        MiseInstallFailure::Other
    }
}

impl<R: MiseRunner + Send + Sync> ToolManager for MiseToolManager<R> {
    fn install(&self, tool: &ManagedToolRef, version: &str) -> Result<PathBuf, WhichcraftError> {
        MiseToolManager::install(self, tool, version)
    }

    fn uninstall(&self, tool: &ManagedToolRef, version: &str) -> Result<(), WhichcraftError> {
        MiseToolManager::uninstall(self, tool, version)
    }

    fn download_size(
        &self,
        tool: &ManagedToolRef,
        version: &str,
    ) -> Result<Option<u64>, WhichcraftError> {
        let Some(kind) = tool.integrated_kind() else {
            return Ok(None);
        };
        if matches!(kind, ToolKind::Java | ToolKind::Python)
            && tool.distribution != ManagedToolRef::integrated(kind)?.distribution
        {
            return Ok(None);
        }
        crate::whichcraft::mise::sizes::download_size(
            kind,
            tool.display_version(version),
            crate::whichcraft::mise::sizes::http_content_length,
        )
    }

    fn list_remote(&self, tool: &ManagedToolRef) -> Result<Vec<RemoteVersion>, WhichcraftError> {
        if tool.integrated_kind() == Some(ToolKind::Flutter) {
            self.ensure_flutter_plugin()?;
        }
        let entries: Vec<serde_json::Value> =
            serde_json::from_slice(&self.run_ok(&["ls-remote", "--json", &tool.backend])?)
                .map_err(|e| WhichcraftError::InvalidInput(format!("parse ls-remote: {e}")))?;
        Ok(entries
            .iter()
            .filter_map(|e| e.get("version")?.as_str())
            .filter(|v| tool.accepts_release(v))
            .map(|v| RemoteVersion {
                version: tool.display_version(v).into(),
                // `mise ls-remote --json` reports no sizes; they must come from elsewhere.
                download_bytes: None,
                install_bytes: None,
            })
            .collect())
    }

    fn registry(&self) -> Result<Vec<RegistryEntry>, WhichcraftError> {
        Ok(serde_json::from_slice(&self.run_ok(&[
            "registry",
            "--json",
            "--hide-aliased",
        ])?)?)
    }

    fn inventory(&self, store: &Path) -> Result<Vec<ManagedInstallation>, WhichcraftError> {
        let rows: std::collections::BTreeMap<String, Vec<serde_json::Value>> =
            serde_json::from_slice(&self.run_ok(&["ls", "--json"])?)?;
        let mut inventory = Vec::new();
        for (key, entries) in rows {
            let Some(tool_ref) = generic_inventory_ref(&key) else {
                continue;
            };
            inventory.extend(managed_rows(&tool_ref, store, installed_ls(&entries)));
        }
        Ok(inventory)
    }

    fn installed(
        &self,
        tool: &ManagedToolRef,
        store: &Path,
    ) -> Result<Vec<ManagedInstallation>, WhichcraftError> {
        let entries = parse_ls(&self.run_ok(&["ls", "--json", &tool.backend])?)?;
        Ok(managed_rows(tool, store, entries).collect())
    }
}

fn managed_rows<'a>(
    tool: &'a ManagedToolRef,
    store: &'a Path,
    entries: impl IntoIterator<Item = LsEntry> + 'a,
) -> impl Iterator<Item = ManagedInstallation> + 'a {
    entries.into_iter().filter_map(move |entry| {
        if !tool.accepts_release(&entry.version) {
            return None;
        }
        Some(ManagedInstallation {
            tool_ref: tool.clone(),
            version: entry.version,
            root: entry.install_path?,
            store: store.into(),
        })
    })
}

struct LsEntry {
    version: String,
    install_path: Option<PathBuf>,
}

/// Parses `mise ls --json <tool>`, which returns an array for a single tool.
fn parse_ls(stdout: &[u8]) -> Result<Vec<LsEntry>, WhichcraftError> {
    let entries: Vec<serde_json::Value> = serde_json::from_slice(stdout)
        .map_err(|e| WhichcraftError::InvalidInput(format!("parse mise ls: {e}")))?;
    Ok(installed_ls(&entries).collect())
}

fn installed_ls(entries: &[serde_json::Value]) -> impl Iterator<Item = LsEntry> + '_ {
    entries
        .iter()
        .filter(|e| e.get("installed").and_then(serde_json::Value::as_bool) == Some(true))
        .filter_map(|e| {
            Some(LsEntry {
                version: e.get("version")?.as_str()?.to_string(),
                install_path: e
                    .get("install_path")
                    .and_then(|p| p.as_str())
                    .map(PathBuf::from),
            })
        })
}

/// The abbreviated commit a plugin is checked out at, from `mise plugins ls --urls --refs`.
fn plugin_ref(listing: &str, name: &str) -> Option<String> {
    listing.lines().find_map(|line| {
        let mut fields = line.split_whitespace();
        (fields.next()? == name).then(|| fields.last().map(str::to_string))?
    })
}

pub use crate::whichcraft::ports::installer_lifecycle::MiseStatus;

pub fn mise_status() -> Result<MiseStatus, WhichcraftError> {
    Ok(MiseStatus {
        version: pinned_version().to_string(),
        present: mise_store_dir()?.join("mise.exe").is_file(),
        download_bytes: pins::MISE_WINDOWS_X64_ZIP_BYTES,
        old_versions: older_mise(&mise_root()?, pinned_version())
            .into_iter()
            .map(|(v, _)| v)
            .collect(),
        fetching: FETCHING.load(std::sync::atomic::Ordering::SeqCst),
    })
}

static FETCHING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn pinned_version() -> &'static str {
    MISE_VERSION.trim_start_matches('v')
}

fn version_key(version: &str) -> Vec<u64> {
    version.split('.').map(|p| p.parse().unwrap_or(0)).collect()
}

/// Version folders under `root` (`<data>\mise`) other than `pinned` that still hold a mise.exe,
/// newest first.
fn older_mise(root: &Path, pinned: &str) -> Vec<(String, PathBuf)> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut found: Vec<(String, PathBuf)> = entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let exe = e.path().join("mise.exe");
            (name != pinned && exe.is_file()).then_some((name, exe))
        })
        .collect();
    found.sort_by_key(|a| std::cmp::Reverse(version_key(&a.0)));
    found
}

/// The mise to uninstall or list with: the pinned one once it is on disk, otherwise the newest
/// one an earlier Whichcraft left (written only after its own hash check), otherwise none.
fn maintenance_choice(
    root: &Path,
    pinned: &str,
    verified: impl Fn(&str, &Path) -> bool,
) -> Option<PathBuf> {
    if root.join(pinned).join("mise.exe").is_file() {
        return None;
    }
    older_mise(root, pinned)
        .into_iter()
        .find(|(version, exe)| verified(version, exe))
        .map(|(_, exe)| exe)
}

fn maintenance_mise() -> Result<PathBuf, WhichcraftError> {
    match maintenance_choice(&mise_root()?, pinned_version(), verified_maintenance_exe) {
        Some(old) => Ok(old),
        None => present_mise(),
    }
}

fn verified_maintenance_exe(version: &str, exe: &Path) -> bool {
    static VERIFIED_OLDER: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);
    let Some((_, expected)) = pins::MISE_MAINTENANCE_PINS
        .iter()
        .find(|(pin, _)| *pin == version)
    else {
        return false;
    };
    if exe
        .parent()
        .and_then(|dir| reusable_mise(&VERIFIED_OLDER, dir))
        .is_some()
    {
        return true;
    }
    if !std::fs::read(exe).is_ok_and(|bytes| sha256_hex(&bytes) == *expected) {
        return false;
    }
    *VERIFIED_OLDER.lock().unwrap_or_else(|e| e.into_inner()) = Some(exe.into());
    true
}

/// After an app update that pins a newer mise: fetch it if an older one shows that managed
/// installations exist, and remove the older ones once the new one has passed its hash check.
/// Returns whether anything was fetched.
fn prepare_in(
    root: &Path,
    pinned: &str,
    fetch: impl FnOnce() -> Result<PathBuf, WhichcraftError>,
) -> Result<bool, WhichcraftError> {
    let old = older_mise(root, pinned);
    if old.is_empty() {
        return Ok(false);
    }
    let fetched = !root.join(pinned).join("mise.exe").is_file();
    fetch()?;
    for (version, _) in old {
        // A copy still running (an uninstall in progress) stays until the next start.
        let _ = std::fs::remove_dir_all(root.join(version));
    }
    Ok(fetched)
}

pub fn prepare_mise() -> Result<bool, WhichcraftError> {
    use std::sync::atomic::Ordering;
    FETCHING.store(true, Ordering::SeqCst);
    let result = prepare_in(&mise_root()?, pinned_version(), ensure_mise);
    FETCHING.store(false, Ordering::SeqCst);
    result
}

/// Application port adapter: pinned mise status and prepare-on-start behaviour.
pub struct MiseInstallerLifecycle;

impl crate::whichcraft::ports::installer_lifecycle::InstallerLifecycle for MiseInstallerLifecycle {
    fn mise_status(&self) -> Result<MiseStatus, WhichcraftError> {
        mise_status()
    }

    fn prepare_mise(&self) -> Result<bool, WhichcraftError> {
        prepare_mise()
    }

    fn download_mise(&self) -> Result<(), WhichcraftError> {
        use std::sync::atomic::Ordering;
        FETCHING.store(true, Ordering::SeqCst);
        let result = ensure_mise().map(|_| ());
        FETCHING.store(false, Ordering::SeqCst);
        result
    }
}

/// The pinned hashes a mise.exe must match before it is run.
struct MisePins<'a> {
    zip_sha256: &'a str,
    exe_sha256: &'a str,
}

const PINNED: MisePins<'static> = MisePins {
    zip_sha256: pins::MISE_WINDOWS_X64_SHA256,
    exe_sha256: pins::MISE_WINDOWS_X64_EXE_SHA256,
};

// Hashing 230 MB costs about a second, so a verified copy is reused.
static VERIFIED: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

fn present_mise() -> Result<PathBuf, WhichcraftError> {
    let dir = mise_store_dir()?;
    if let Some(exe) = reusable_mise(&VERIFIED, &dir) {
        return Ok(exe);
    }
    let exe = dir.join("mise.exe");
    if !std::fs::read(&exe).is_ok_and(|bytes| sha256_hex(&bytes) == PINNED.exe_sha256) {
        return Err(WhichcraftError::PinnedMiseUnavailable);
    }
    *VERIFIED.lock().unwrap_or_else(|e| e.into_inner()) = Some(exe.clone());
    Ok(exe)
}

fn ensure_mise() -> Result<PathBuf, WhichcraftError> {
    // The background fetch and an install started meanwhile must not download twice.
    static DOWNLOAD: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let dir = mise_store_dir()?;
    if let Some(exe) = reusable_mise(&VERIFIED, &dir) {
        return Ok(exe);
    }
    let _guard = DOWNLOAD.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(exe) = reusable_mise(&VERIFIED, &dir) {
        return Ok(exe);
    }
    let exe = verified_mise(&dir, &PINNED, download_mise_zip)?;
    *VERIFIED.lock().unwrap_or_else(|e| e.into_inner()) = Some(exe.clone());
    Ok(exe)
}

/// The cached verified mise.exe, but only for the current data dir and while it is still on
/// disk: a changed data dir or a deleted copy is verified (and fetched) again.
fn reusable_mise(cache: &std::sync::Mutex<Option<PathBuf>>, dir: &Path) -> Option<PathBuf> {
    let cached = cache.lock().unwrap_or_else(|e| e.into_inner()).clone()?;
    (cached.parent() == Some(dir) && cached.is_file()).then_some(cached)
}

fn mise_root() -> Result<PathBuf, WhichcraftError> {
    Ok(crate::whichcraft::persistence::whichcraft_data_dir()?.join("mise"))
}

fn mise_store_dir() -> Result<PathBuf, WhichcraftError> {
    Ok(mise_root()?.join(pinned_version()))
}

fn download_mise_zip() -> Result<Vec<u8>, WhichcraftError> {
    fetch_body(pins::mise_download_url())
}

fn fetch_body(url: impl reqwest::IntoUrl) -> Result<Vec<u8>, WhichcraftError> {
    let failed = |e: reqwest::Error| WhichcraftError::Mise(format!("Could not download mise: {e}"));
    Ok(reqwest::blocking::get(url)
        .and_then(reqwest::blocking::Response::error_for_status)
        .map_err(failed)?
        .bytes()
        .map_err(failed)?
        .to_vec())
}

fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// Returns `dir\mise.exe` only once it matches the pinned hash. A missing or damaged copy is
/// fetched again; the new copy is written under a temporary name and renamed into place only
/// after its hash checks out, so an interrupted extraction never leaves a `mise.exe` behind.
fn verified_mise(
    dir: &Path,
    pins: &MisePins,
    fetch_zip: impl FnOnce() -> Result<Vec<u8>, WhichcraftError>,
) -> Result<PathBuf, WhichcraftError> {
    let exe = dir.join("mise.exe");
    if let Ok(bytes) = std::fs::read(&exe) {
        if sha256_hex(&bytes) == pins.exe_sha256 {
            return Ok(exe);
        }
        std::fs::remove_file(&exe)
            .map_err(|e| WhichcraftError::Mise(format!("remove damaged mise.exe: {e}")))?;
    }

    let zip_bytes = fetch_zip()?;
    if sha256_hex(&zip_bytes) != pins.zip_sha256 {
        return Err(WhichcraftError::Mise(
            "mise download SHA256 mismatch".into(),
        ));
    }
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(zip_bytes))
        .map_err(|e| WhichcraftError::Mise(format!("zip: {e}")))?;
    let mut exe_bytes = Vec::new();
    let mut found = false;
    for i in 0..archive.len() {
        let mut file = archive
            .by_index(i)
            .map_err(|e| WhichcraftError::Mise(format!("zip entry: {e}")))?;
        let name = file
            .name()
            .map_err(|e| WhichcraftError::Mise(format!("zip entry name: {e}")))?;
        if name.ends_with("/mise.exe") || name == "mise.exe" {
            std::io::Read::read_to_end(&mut file, &mut exe_bytes)
                .map_err(|e| WhichcraftError::Mise(format!("extract mise: {e}")))?;
            found = true;
            break;
        }
    }
    if !found {
        return Err(WhichcraftError::Mise("mise.exe not found in zip".into()));
    }
    if sha256_hex(&exe_bytes) != pins.exe_sha256 {
        return Err(WhichcraftError::Mise(
            "extracted mise.exe SHA256 mismatch".into(),
        ));
    }

    std::fs::create_dir_all(dir)
        .map_err(|e| WhichcraftError::Mise(format!("create mise dir: {e}")))?;
    let partial = dir.join("mise.exe.partial");
    std::fs::write(&partial, &exe_bytes)
        .map_err(|e| WhichcraftError::Mise(format!("write mise: {e}")))?;
    std::fs::rename(&partial, &exe)
        .map_err(|e| WhichcraftError::Mise(format!("move mise into place: {e}")))?;
    Ok(exe)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// Records every mise invocation and answers from canned stdout keyed by the joined args.
    #[derive(Default)]
    struct FakeRunner {
        calls: std::sync::Mutex<Vec<String>>,
        replies: HashMap<String, String>,
        /// Commands (joined args) that fail, like a dropped connection mid-download.
        failing: Vec<String>,
    }

    impl FakeRunner {
        fn reply(mut self, args: &str, stdout: &str) -> Self {
            self.replies.insert(args.into(), stdout.into());
            self
        }

        fn fail(mut self, args: &str) -> Self {
            self.failing.push(args.into());
            self
        }
    }

    impl MiseRunner for FakeRunner {
        fn run(&self, args: &[&str]) -> Result<MiseOutput, WhichcraftError> {
            let key = args.join(" ");
            self.calls.lock().unwrap().push(key.clone());
            Ok(MiseOutput {
                success: !self.failing.contains(&key),
                code: Some(1),
                stdout: self
                    .replies
                    .get(&key)
                    .cloned()
                    .unwrap_or_default()
                    .into_bytes(),
                stderr: b"network unreachable".to_vec(),
            })
        }
    }

    #[test]
    fn a_failed_install_is_cleaned_out_of_the_store() {
        let mgr = MiseToolManager::with_runner(FakeRunner::default().fail("install node@22.23.4"));
        let err = mgr
            .install(
                &ManagedToolRef::integrated(ToolKind::Node).unwrap(),
                "22.23.4",
            )
            .unwrap_err();
        assert!(err.to_string().contains("network unreachable"));
        assert!(matches!(
            err,
            WhichcraftError::MiseInstall {
                reason: MiseInstallFailure::Network,
                ..
            }
        ));
        assert_eq!(
            *mgr.runner.calls.lock().unwrap(),
            vec![
                "install node@22.23.4".to_string(),
                "uninstall node@22.23.4".to_string()
            ]
        );
    }

    #[test]
    fn pinned_mise_diagnostics_distinguish_asset_checksum_and_network_failures() {
        assert_eq!(
            install_failure("unsupported env: windows/amd64"),
            MiseInstallFailure::Windows
        );
        assert_eq!(
            install_failure("checksum mismatch for release asset"),
            MiseInstallFailure::Checksum
        );
        assert_eq!(
            install_failure("fetching checksum file: error sending request"),
            MiseInstallFailure::Network
        );
        assert_eq!(
            install_failure("failed to write the download state file"),
            MiseInstallFailure::Other
        );
    }

    #[test]
    fn an_install_that_just_stops_says_so_instead_of_showing_the_banner() {
        let banner = "mise by @jdx – installing 1 tool\n";
        assert_eq!(
            install_failure_message(banner, Some(1)),
            "mise stopped before the install finished and reported no error (exit code 1)"
        );
        let with_output = install_failure_message(&format!("{banner}python 3.13 extract\n"), None);
        assert!(with_output.contains("exit code unknown"), "{with_output}");
        assert!(with_output.ends_with("Its last output:\npython 3.13 extract"));
        // An error mise reported itself is the explanation, without the banner.
        assert_eq!(
            install_failure_message(&format!("{banner}mise ERROR disk full\n"), Some(1)),
            "mise ERROR disk full"
        );
    }

    #[test]
    fn only_installs_end_with_the_app() {
        assert!(ends_with_app(&["install", "node@22.12.0"]));
        assert!(!ends_with_app(&["uninstall", "node@22.12.0"]));
        assert!(!ends_with_app(&["plugins", "install", "flutter", "url"]));
    }

    #[test]
    fn a_failed_mise_download_is_not_called_invalid_input() {
        let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let offline = format!("http://{}/mise.zip", closed.local_addr().unwrap());
        drop(closed);
        let error = fetch_body(offline).unwrap_err().to_string();
        assert!(error.starts_with("Could not download mise: "), "{error}");
    }

    #[test]
    fn a_missing_mise_release_is_a_failed_download_not_a_bad_hash() {
        use std::io::{Read, Write};
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/mise.zip", server.local_addr().unwrap());
        let answer = std::thread::spawn(move || {
            let (mut stream, _) = server.accept().unwrap();
            let _ = stream.read(&mut [0; 1024]);
            stream
                .write_all(
                    b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                )
                .unwrap();
        });
        let error = fetch_body(url).unwrap_err().to_string();
        answer.join().unwrap();
        assert!(error.starts_with("Could not download mise: "), "{error}");
        assert!(error.contains("404"), "{error}");
    }

    fn put_mise(root: &Path, version: &str) -> PathBuf {
        let dir = root.join(version);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("mise.exe"), version).unwrap();
        dir.join("mise.exe")
    }

    #[test]
    fn a_verified_mise_is_reused_only_for_its_own_data_dir_while_on_disk() {
        let first = tempfile::tempdir().unwrap();
        let second = tempfile::tempdir().unwrap();
        let exe = put_mise(first.path(), "2026.1.0");
        let dir = exe.parent().unwrap().to_path_buf();
        let cache = std::sync::Mutex::new(Some(exe.clone()));

        assert_eq!(reusable_mise(&cache, &dir), Some(exe.clone()));
        assert_eq!(
            reusable_mise(&cache, &second.path().join("2026.1.0")),
            None,
            "another data dir"
        );
        std::fs::remove_file(&exe).unwrap();
        assert_eq!(
            reusable_mise(&cache, &dir),
            None,
            "deleted since it was verified"
        );
        assert_eq!(reusable_mise(&std::sync::Mutex::new(None), &dir), None);
    }

    #[test]
    fn maintenance_uses_the_newest_old_mise_until_the_pinned_one_arrives() {
        let dir = tempfile::tempdir().unwrap();
        put_mise(dir.path(), "2026.2.1");
        let newest_old = put_mise(dir.path(), "2026.10.3");
        put_mise(dir.path(), "2026.9.30");
        assert_eq!(
            maintenance_choice(dir.path(), "2026.11.0", |_, _| true),
            Some(newest_old)
        );
        put_mise(dir.path(), "2026.11.0");
        assert_eq!(
            maintenance_choice(dir.path(), "2026.11.0", |_, _| true),
            None,
            "the pinned one is used once present"
        );
    }

    #[test]
    fn old_mise_is_removed_only_after_the_new_one_verifies() {
        let dir = tempfile::tempdir().unwrap();
        let old = put_mise(dir.path(), "2026.10.3");
        let err = prepare_in(dir.path(), "2026.11.0", || {
            Err(WhichcraftError::InvalidInput("offline".into()))
        });
        assert!(err.is_err());
        assert!(
            old.exists(),
            "offline: the old mise stays usable for uninstall and listing"
        );

        let fetched = prepare_in(dir.path(), "2026.11.0", || {
            Ok(put_mise(dir.path(), "2026.11.0"))
        })
        .unwrap();
        assert!(fetched);
        assert!(!old.exists());
        assert_eq!(
            maintenance_choice(dir.path(), "2026.11.0", |_, _| true),
            None
        );
    }

    #[test]
    fn nothing_is_fetched_when_no_earlier_mise_was_ever_used() {
        let dir = tempfile::tempdir().unwrap();
        let fetched = prepare_in(dir.path(), "2026.11.0", || panic!("must not download")).unwrap();
        assert!(!fetched);
    }

    #[test]
    fn uninstall_names_the_version_the_way_mise_stored_it() {
        let mgr = MiseToolManager::with_runner(FakeRunner::default());
        mgr.uninstall(
            &ManagedToolRef::integrated(ToolKind::Java).unwrap(),
            "temurin-21.0.12+101.0.LTS",
        )
        .unwrap();
        mgr.uninstall(
            &ManagedToolRef::integrated(ToolKind::Flutter).unwrap(),
            "3.32.4-stable",
        )
        .unwrap();
        assert_eq!(
            *mgr.runner.calls.lock().unwrap(),
            vec![
                "uninstall java@temurin-21.0.12+101.0.LTS".to_string(),
                "uninstall vfox:jdx/vfox-flutter@3.32.4-stable".to_string()
            ]
        );
    }

    // Shape of `mise ls --json java` as seen in spike 3.
    const JAVA_LS: &str = r#"[{"version":"temurin-21.0.12+101.0.LTS","install_path":"C:\\store\\data\\installs\\java\\temurin-21.0.12+101.0.LTS","installed":true,"active":false}]"#;

    #[test]
    fn java_installs_as_temurin_vendor_of_java_tool() {
        let mgr =
            MiseToolManager::with_runner(FakeRunner::default().reply("ls --json java", JAVA_LS));
        let path = mgr
            .install(
                &ManagedToolRef::integrated(ToolKind::Java).unwrap(),
                "21.0.12+101.0.LTS",
            )
            .expect("install");
        assert_eq!(
            mgr.runner.calls.lock().unwrap().first().map(String::as_str),
            Some("install java@temurin-21.0.12+101.0.LTS")
        );
        assert!(path.ends_with("temurin-21.0.12+101.0.LTS"));
    }

    #[test]
    fn java_remote_versions_are_temurin_only() {
        let remote = r#"[{"version":"graalvm-community-25.0.3"},{"version":"temurin-21.0.12+101.0.LTS"},{"version":"temurin-jre-21.0.12"},{"version":"zulu-javafx-21.0.1"},{"version":"zulu-21.0.1"}]"#;
        let mgr = MiseToolManager::with_runner(
            FakeRunner::default().reply("ls-remote --json java", remote),
        );
        let versions = mgr
            .list_remote(&ManagedToolRef::integrated(ToolKind::Java).unwrap())
            .unwrap();
        assert_eq!(versions.len(), 1);
        assert_eq!(versions[0].version, "21.0.12+101.0.LTS");
        assert_eq!(versions[0].download_bytes, None);
        let zulu = ManagedToolRef {
            backend: "java".into(),
            distribution: Some("zulu".into()),
        };
        assert_eq!(mgr.list_remote(&zulu).unwrap()[0].version, "zulu-21.0.1");
        assert!(mgr.install(&zulu, "zulu-javafx-21.0.1").is_err());
    }

    #[test]
    fn cpython_only_lists_and_installs_cpython_releases() {
        let runner = FakeRunner::default().reply(
            "ls-remote --json python",
            r#"[{"version":"pypy3.10-7.3.23"},{"version":"3.13.2"}]"#,
        );
        let mgr = MiseToolManager::with_runner(runner);
        let versions = mgr
            .list_remote(&ManagedToolRef::integrated(ToolKind::Python).unwrap())
            .unwrap();
        assert_eq!(
            versions
                .iter()
                .map(|v| v.version.as_str())
                .collect::<Vec<_>>(),
            ["3.13.2"]
        );
        assert!(mgr
            .install(
                &ManagedToolRef::integrated(ToolKind::Python).unwrap(),
                "pypy3.10-7.3.23"
            )
            .is_err());
        assert_eq!(
            *mgr.runner.calls.lock().unwrap(),
            ["ls-remote --json python"]
        );
    }

    #[test]
    fn install_path_matches_the_exact_version_only() {
        let ls = r#"[{"version":"22.13.0","installed":false,"install_path":"C:\\n\\22.13.0"},{"version":"22.1.0","installed":true,"install_path":"C:\\n\\22.1.0"}]"#;
        let mgr = MiseToolManager::with_runner(FakeRunner::default().reply("ls --json node", ls));
        assert_eq!(
            mgr.install_path(
                &ManagedToolRef::integrated(ToolKind::Node).unwrap(),
                "22.1.0"
            )
            .unwrap(),
            PathBuf::from("C:\\n\\22.1.0")
        );
        assert!(mgr
            .install_path(&ManagedToolRef::integrated(ToolKind::Node).unwrap(), "22.1")
            .is_err());
    }

    #[test]
    fn inventory_skips_entries_mise_reports_as_not_installed() {
        let ls = r#"{"core:bun":[{"version":"1.4.3","installed":true,"install_path":"C:/s/_mise/data/installs/bun/1.4.3"},{"version":"1.4.4","installed":false,"install_path":"C:/s/_mise/data/installs/bun/1.4.4"}],"node":[{"version":"22.1.0","installed":true,"install_path":"C:/n"}]}"#;
        let mgr = MiseToolManager::with_runner(FakeRunner::default().reply("ls --json", ls));
        let rows = mgr.inventory(Path::new("C:/s")).unwrap();
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert_eq!(rows[0].version, "1.4.3");
        assert_eq!(rows[0].tool_ref.backend, "core:bun");
    }

    #[test]
    fn the_registry_is_read_with_the_hide_aliased_flag_and_nothing_else() {
        let mgr = MiseToolManager::with_runner(FakeRunner::default().reply(
            "registry --json --hide-aliased",
            r#"[{"short":"bun","backends":["core:bun"]}]"#,
        ));
        assert_eq!(mgr.registry().unwrap()[0].short, "bun");
        assert_eq!(
            *mgr.runner.calls.lock().unwrap(),
            ["registry --json --hide-aliased"]
        );
    }

    #[test]
    fn mise_starts_in_the_store_and_only_the_store_configures_it() {
        let store = PathBuf::from("C:\\Stores\\Tools\\_mise");
        let inherited = [
            "MISE_SYSTEM_CONFIG_FILE",
            "mise_backends_node",
            "MISE_NODE_VERSION",
            "PATH",
        ]
        .map(std::ffi::OsString::from);
        let cmd = isolated_command(Path::new("mise.exe"), &store, inherited.into_iter());

        // A mise.toml in the app's working directory or above the store is never reached.
        assert_eq!(cmd.get_current_dir(), Some(store.as_path()));
        let envs: HashMap<String, Option<String>> = cmd
            .get_envs()
            .map(|(k, v)| {
                (
                    k.to_string_lossy().into_owned(),
                    v.map(|v| v.to_string_lossy().into_owned()),
                )
            })
            .collect();
        assert_eq!(
            envs["MISE_CEILING_PATHS"].as_deref(),
            Some(store.to_str().unwrap())
        );
        // The system config points at a file that is never created, so an inherited one is replaced.
        let system = envs["MISE_SYSTEM_CONFIG_FILE"].clone().expect("set");
        assert_eq!(
            PathBuf::from(&system),
            store.join("config").join("system.toml")
        );
        // Other inherited MISE_* variables are removed, whatever their case; non-mise ones stay.
        assert_eq!(envs["mise_backends_node"], None);
        assert_eq!(envs["MISE_NODE_VERSION"], None);
        assert!(!envs.contains_key("PATH"));
        // Every directory mise writes to lives in the store.
        for key in [
            "MISE_DATA_DIR",
            "MISE_CACHE_DIR",
            "MISE_STATE_DIR",
            "MISE_CONFIG_DIR",
        ] {
            assert!(PathBuf::from(envs[key].as_deref().unwrap()).starts_with(&store));
        }
    }

    #[test]
    fn a_distribution_token_is_passed_to_mise_unchanged() {
        let zulu = ManagedToolRef {
            backend: "java".into(),
            distribution: Some("zulu".into()),
        };
        let mgr = MiseToolManager::with_runner(FakeRunner::default());
        let _ = mgr.install(&zulu, "zulu-21.0.5");
        assert_eq!(
            mgr.runner.calls.lock().unwrap().first().map(String::as_str),
            Some("install java@zulu-21.0.5")
        );
    }

    #[test]
    fn flutter_install_pins_the_plugin_first() {
        let runner = FakeRunner::default().reply(
            "ls --json vfox:jdx/vfox-flutter",
            r#"[{"version":"3.47.7","installed":true,"install_path":"C:\\f\\3.47.7"}]"#,
        );
        let mgr = MiseToolManager::with_runner(runner);
        mgr.install(
            &ManagedToolRef::integrated(ToolKind::Flutter).unwrap(),
            "3.47.7",
        )
        .unwrap();
        let calls = mgr.runner.calls.lock().unwrap();
        let pinned = format!(
            "plugins install vfox-jdx-vfox-flutter https://github.com/jdx/vfox-flutter#{}",
            pins::VFOX_FLUTTER_PLUGIN_SHA
        );
        let pin_at = calls
            .iter()
            .position(|c| *c == pinned)
            .expect("plugin installed at full SHA");
        let install_at = calls
            .iter()
            .position(|c| c.starts_with("install "))
            .unwrap();
        assert!(pin_at < install_at);
    }

    #[test]
    fn flutter_plugin_at_another_ref_is_replaced() {
        let runner = FakeRunner::default().reply(
            "plugins ls --urls --refs",
            "vfox-jdx-vfox-flutter  https://github.com/jdx/vfox-flutter  HEAD 2b8eaef\n",
        );
        let mgr = MiseToolManager::with_runner(runner);
        mgr.ensure_flutter_plugin().unwrap();
        let calls = mgr.runner.calls.lock().unwrap();
        assert!(calls.contains(&"plugins uninstall vfox-jdx-vfox-flutter".to_string()));
        assert!(calls.iter().any(|c| c.starts_with("plugins install ")));
    }

    /// A real clone takes a moment, and until it ends the plugin folder is only half there.
    #[derive(Default)]
    struct CloningRunner {
        installed: std::sync::atomic::AtomicBool,
        installs: std::sync::atomic::AtomicUsize,
    }

    impl MiseRunner for CloningRunner {
        fn run(&self, args: &[&str]) -> Result<MiseOutput, WhichcraftError> {
            use std::sync::atomic::Ordering::SeqCst;
            let mut success = true;
            let mut stdout = String::new();
            match args[0] {
                "plugins" if args[1] == "install" => {
                    self.installs.fetch_add(1, SeqCst);
                    std::thread::sleep(std::time::Duration::from_millis(150));
                    self.installed.store(true, SeqCst);
                }
                "plugins" if self.installed.load(SeqCst) => {
                    stdout = format!(
                        "vfox-jdx-vfox-flutter  https://github.com/jdx/vfox-flutter  HEAD {}
",
                        &pins::VFOX_FLUTTER_PLUGIN_SHA[..7]
                    );
                }
                "ls-remote" => {
                    success = self.installed.load(SeqCst);
                    stdout = "[]".to_string();
                }
                _ => {}
            }
            Ok(MiseOutput {
                success,
                code: Some(i32::from(!success)),
                stdout: stdout.into_bytes(),
                stderr: b"module 'metadata' not found".to_vec(),
            })
        }
    }

    #[test]
    fn listing_flutter_twice_at_once_clones_its_plugin_once() {
        let mgr = MiseToolManager::with_runner(CloningRunner::default());
        std::thread::scope(|scope| {
            let lists: Vec<_> = (0..2)
                .map(|_| {
                    scope.spawn(|| {
                        mgr.list_remote(&ManagedToolRef::integrated(ToolKind::Flutter).unwrap())
                    })
                })
                .collect();
            for list in lists {
                assert!(list.join().unwrap().is_ok());
            }
        });
        let installs = mgr
            .runner
            .installs
            .load(std::sync::atomic::Ordering::SeqCst);
        assert_eq!(installs, 1);
    }

    #[test]
    fn flutter_plugin_already_pinned_is_left_alone() {
        let listing = format!(
            "vfox-jdx-vfox-flutter  https://github.com/jdx/vfox-flutter  HEAD {}\n",
            &pins::VFOX_FLUTTER_PLUGIN_SHA[..7]
        );
        let mgr = MiseToolManager::with_runner(
            FakeRunner::default().reply("plugins ls --urls --refs", &listing),
        );
        mgr.ensure_flutter_plugin().unwrap();
        assert_eq!(
            *mgr.runner.calls.lock().unwrap(),
            vec!["plugins ls --urls --refs".to_string()]
        );
    }

    fn zip_with_exe(exe: &[u8]) -> Vec<u8> {
        let mut buf = std::io::Cursor::new(Vec::new());
        let mut zip = zip::ZipWriter::new(&mut buf);
        zip.start_file(
            "mise/bin/mise.exe",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
        std::io::Write::write_all(&mut zip, exe).unwrap();
        zip.finish().unwrap();
        buf.into_inner()
    }

    fn pins_for(zip: &[u8], exe: &[u8]) -> (String, String) {
        (sha256_hex(zip), sha256_hex(exe))
    }

    #[test]
    fn a_good_existing_mise_is_used_without_downloading() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("mise.exe"), b"real-mise").unwrap();
        let (z, e) = pins_for(b"unused", b"real-mise");
        let pins = MisePins {
            zip_sha256: &z,
            exe_sha256: &e,
        };
        let exe = verified_mise(dir.path(), &pins, || panic!("should not download")).unwrap();
        assert_eq!(std::fs::read(exe).unwrap(), b"real-mise");
    }

    #[test]
    fn a_damaged_existing_mise_is_replaced() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("mise.exe"), b"half-writ").unwrap();
        let zip = zip_with_exe(b"real-mise");
        let (z, e) = pins_for(&zip, b"real-mise");
        let pins = MisePins {
            zip_sha256: &z,
            exe_sha256: &e,
        };
        let exe = verified_mise(dir.path(), &pins, || Ok(zip.clone())).unwrap();
        assert_eq!(std::fs::read(exe).unwrap(), b"real-mise");
        assert!(!dir.path().join("mise.exe.partial").exists());
    }

    #[test]
    fn a_download_with_the_wrong_hash_leaves_no_mise_behind() {
        let dir = tempfile::tempdir().unwrap();
        let zip = zip_with_exe(b"tampered");
        let (_, e) = pins_for(&zip, b"real-mise");
        let pins = MisePins {
            zip_sha256: "0000",
            exe_sha256: &e,
        };
        assert!(verified_mise(dir.path(), &pins, || Ok(zip.clone())).is_err());
        assert!(!dir.path().join("mise.exe").exists());
    }

    #[test]
    fn an_exe_that_does_not_match_its_pin_is_not_installed() {
        let dir = tempfile::tempdir().unwrap();
        let zip = zip_with_exe(b"other-build");
        let (z, e) = pins_for(&zip, b"real-mise");
        let pins = MisePins {
            zip_sha256: &z,
            exe_sha256: &e,
        };
        assert!(verified_mise(dir.path(), &pins, || Ok(zip.clone())).is_err());
        assert!(!dir.path().join("mise.exe").exists());
    }

    #[test]
    fn git_cannot_be_installed() {
        assert!(ManagedToolRef::integrated(ToolKind::Git).is_err());
    }

    #[test]
    fn offline_engine_requires_the_qualified_executable_hash() {
        let dir = tempfile::tempdir().unwrap();
        for version in ["2026.9.18", "2026.99.0"] {
            let folder = dir.path().join(version);
            std::fs::create_dir(&folder).unwrap();
            std::fs::write(folder.join("mise.exe"), b"not the qualified engine").unwrap();
        }
        assert_eq!(
            maintenance_choice(dir.path(), pinned_version(), verified_maintenance_exe),
            None
        );
    }
}
