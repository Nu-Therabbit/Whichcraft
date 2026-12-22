use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::env_store::EnvBackend;
use crate::error::WhichcraftError;
use crate::path_manage;
use crate::whichcraft::domain::managed_tool::ManagedToolRef;
use crate::whichcraft::domain::store_layout;
use crate::whichcraft::domain::InstallerKind;
use crate::whichcraft::domain::ToolInstallation;
use crate::whichcraft::domain::ToolInstallationView;
use crate::whichcraft::domain::ToolKind;
use crate::whichcraft::ports::installer_catalog::InstallerCatalog;
use crate::whichcraft::ports::machine::Machine;
use crate::whichcraft::ports::store::Store;
use crate::whichcraft::tools::{command_name, infer_root_from_command_dir, paths_equal};

#[derive(Debug, Clone, Copy)]
pub struct ToolDiscoveryOptions {
    pub include_standard_locations: bool,
}

impl Default for ToolDiscoveryOptions {
    fn default() -> Self {
        Self {
            include_standard_locations: true,
        }
    }
}

pub fn list_tool_installations<B: EnvBackend>(
    backend: &B,
    store: &dyn Store,
    machine: &dyn Machine,
    catalog: &dyn InstallerCatalog,
    tool: ToolKind,
    selected_root: Option<&Path>,
) -> Result<Vec<ToolInstallationView>, WhichcraftError> {
    list_tool_installations_with_options(
        backend,
        store,
        machine,
        catalog,
        tool,
        selected_root,
        ToolDiscoveryOptions::default(),
    )
}

pub fn list_tool_installations_with_options<B: EnvBackend>(
    backend: &B,
    store: &dyn Store,
    machine: &dyn Machine,
    catalog: &dyn InstallerCatalog,
    tool: ToolKind,
    selected_root: Option<&Path>,
    options: ToolDiscoveryOptions,
) -> Result<Vec<ToolInstallationView>, WhichcraftError> {
    let settings = store.settings()?;
    let user = backend.read_user()?;
    let system = backend.read_system()?;
    let user_path = user.get("Path").map(|v| v.value.as_str()).unwrap_or("");
    let system_path = system.get("Path").map(|v| v.value.as_str()).unwrap_or("");
    let pathext = user
        .get("PATHEXT")
        .or_else(|| system.get("PATHEXT"))
        .map(|v| v.value.as_str())
        .unwrap_or("");

    let cmd = command_name(tool);
    let expand = crate::whichcraft::application::registry_expander(&user, &system, machine);
    let effective = path_manage::check_command_with(
        cmd,
        user_path,
        system_path,
        pathext,
        &expand,
        |p: &str| machine.dir_exists(p),
    );
    let effective_root = effective
        .hits
        .first()
        .and_then(|hit| infer_root_from_command_dir(tool, Path::new(&hit.directory)));

    let mut roots: HashSet<PathBuf> = HashSet::new();
    // A PATH entry is the folder that holds the command (`Go\bin`), so it maps to its root as is.
    for dir in path_dirs(user_path, &expand).chain(path_dirs(system_path, &expand)) {
        if let Some(root) = infer_root_from_command_dir(tool, &dir) {
            roots.insert(root);
        }
    }

    if tool == ToolKind::Java {
        roots.extend(
            crate::whichcraft::application::java_inventory::discover_java_roots(
                machine,
                user_path,
                system_path,
                &user,
                &system,
                &catalog.install_roots(),
                options.include_standard_locations,
            ),
        );
    }

    for scan in &settings.scan_roots {
        if machine.is_dir(scan) {
            walk_scan_root(machine, tool, scan, 4, &mut roots);
        }
    }

    if options.include_standard_locations {
        append_standard_roots(machine, tool, &mut roots);
    }

    let stores = settings.all_install_stores();
    for store in &stores {
        append_managed_roots(machine, tool, store, &mut roots);
    }

    let mut by_root: HashMap<PathBuf, ToolInstallation> = HashMap::new();
    for root in roots {
        let managed = stores.iter().any(|s| root.starts_with(s));
        if let Some(inst) = machine.probe(tool, &root, managed) {
            by_root.entry(inst.root.clone()).or_insert(inst);
        }
    }

    let mut views: Vec<ToolInstallationView> = by_root
        .into_values()
        .map(|installation| {
            let available = machine.is_dir(&installation.root)
                && machine
                    .probe(tool, &installation.root, installation.managed)
                    .is_some();
            let effective_match = effective_root
                .as_ref()
                .is_some_and(|r| paths_equal(r, &installation.root));
            let selected = selected_root.is_some_and(|sel| paths_equal(sel, &installation.root));
            let installer_kind = if installation.managed {
                InstallerKind::ManagedByWhichcraft
            } else {
                catalog.kind_for_root(tool, &installation.root)
            };
            let mismatch_reason = if selected && !effective_match {
                Some(format!(
                    "system_path_may_shadow: effective {cmd} is not this installation"
                ))
            } else {
                None
            };
            ToolInstallationView {
                installation,
                effective: effective_match,
                selected,
                available,
                installer_kind,
                mismatch_reason,
            }
        })
        .collect();

    views.sort_by(|a, b| {
        a.installation
            .version
            .cmp(&b.installation.version)
            .then_with(|| a.installation.root.cmp(&b.installation.root))
    });
    Ok(views)
}

/// Keeps a remembered selection visible after its folder disappeared, marked unavailable (D-5)
/// rather than silently dropped as if it had been uninstalled.
pub fn with_missing_selection(
    mut views: Vec<ToolInstallationView>,
    selection: Option<&crate::whichcraft::domain::selection::ToolSelection>,
) -> Vec<ToolInstallationView> {
    let Some(sel) = selection else {
        return views;
    };
    if views
        .iter()
        .any(|v| paths_equal(&v.installation.root, &sel.root))
    {
        return views;
    }
    views.push(ToolInstallationView {
        installation: ToolInstallation {
            tool: sel.tool,
            vendor: sel.vendor.clone(),
            version: sel.version.clone(),
            root: sel.root.clone(),
            managed: false,
        },
        effective: false,
        selected: true,
        available: false,
        installer_kind: InstallerKind::FolderOnly,
        mismatch_reason: Some("unavailable: the selected installation's folder is missing".into()),
    });
    views
}

/// PATH entries as folders: variables expanded, trailing separators dropped (`nodejs\` = `nodejs`).
fn path_dirs<'a>(
    path: &'a str,
    expand: &'a dyn Fn(&str) -> String,
) -> impl Iterator<Item = PathBuf> + 'a {
    path.split(';')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(move |s| PathBuf::from(expand(s).trim_end_matches(['\\', '/'])))
}

fn walk_scan_root(
    machine: &dyn Machine,
    tool: ToolKind,
    dir: &Path,
    depth: u8,
    out: &mut HashSet<PathBuf>,
) {
    if depth == 0 {
        return;
    }
    if let Some(inst) = machine.probe(tool, dir, false) {
        out.insert(inst.root);
        return;
    }
    for path in machine.entries(dir) {
        if machine.is_dir(&path) {
            walk_scan_root(machine, tool, &path, depth - 1, out);
        }
    }
}

fn append_standard_roots(machine: &dyn Machine, tool: ToolKind, out: &mut HashSet<PathBuf>) {
    let pf = machine.env_var("ProgramFiles").map(PathBuf::from);
    let local = machine.env_var("LOCALAPPDATA").map(PathBuf::from);
    match tool {
        ToolKind::Node => {
            if let Some(p) = pf {
                out.insert(p.join("nodejs"));
            }
        }
        ToolKind::Go => {
            if let Some(p) = pf {
                out.insert(p.join("Go"));
            }
        }
        ToolKind::Git => {
            if let Some(p) = pf {
                out.insert(p.join("Git"));
            }
        }
        ToolKind::Python => {
            if let Some(local) = local {
                // python.org installers: %LOCALAPPDATA%\Programs\Python\Python313 and siblings.
                out.extend(machine.entries(&local.join("Programs").join("Python")));
                // Python install manager: %LOCALAPPDATA%\Python\pythoncore-*. Its Python\bin folder
                // on PATH only holds hard links, so PATH alone never finds these.
                out.extend(
                    machine
                        .entries(&local.join("Python"))
                        .into_iter()
                        .filter(|p| {
                            machine.is_dir(p)
                                && p.file_name()
                                    .and_then(|n| n.to_str())
                                    .is_some_and(|n| n.starts_with("pythoncore-"))
                        }),
                );
            }
        }
        _ => {}
    }
}

/// Version folders mise installed in `store`. Its alias junctions (`latest`, `22`, …) are
/// left to `probe_tool_root`, which rejects reparse points.
fn append_managed_roots(
    machine: &dyn Machine,
    tool: ToolKind,
    store: &Path,
    out: &mut HashSet<PathBuf>,
) {
    let Ok(tool) = ManagedToolRef::integrated(tool) else {
        return;
    };
    let Some(tool_dir) = store_layout::mise_installs_dir(store, &tool) else {
        return;
    };
    for path in machine.entries(&tool_dir) {
        // Cut off halfway, an install can already hold the files that identify the tool.
        let unfinished = store_layout::mise_incomplete_marker(store, &tool, &path)
            .is_some_and(|marker| machine.is_file(&marker));
        if machine.is_dir(&path) && !unfinished {
            out.insert(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::env_store::MemBackend;
    use crate::whichcraft::adapters::local::LocalMachine;
    use crate::whichcraft::fake::FakeInstallerCatalog;
    use crate::whichcraft::persistence::FileStore;

    fn leak(s: &str) -> &'static str {
        Box::leak(s.to_string().into_boxed_str())
    }

    fn fake_jdk(dir: &Path, name: &str, version: &str) -> PathBuf {
        let jdk = dir.join(name);
        std::fs::create_dir_all(jdk.join("bin")).unwrap();
        std::fs::write(
            jdk.join("release"),
            format!("IMPLEMENTOR=\"Eclipse Adoptium\"\nJAVA_VERSION=\"{version}\"\n"),
        )
        .unwrap();
        std::fs::write(jdk.join("bin").join("java.exe"), b"").unwrap();
        jdk
    }

    fn java_views(backend: &MemBackend, selected: Option<&Path>) -> Vec<ToolInstallationView> {
        list_tool_installations_with_options(
            backend,
            &FileStore,
            &LocalMachine,
            &FakeInstallerCatalog::default(),
            ToolKind::Java,
            selected,
            ToolDiscoveryOptions {
                include_standard_locations: false,
            },
        )
        .unwrap()
    }

    #[test]
    fn a_managed_version_whose_install_was_cut_off_is_not_listed() {
        let dir = tempfile::tempdir().unwrap();
        let store = dir.path();
        let installs = store.join(r"_mise\data\installs\java");
        let done = fake_jdk(&installs, "temurin-21.0.13", "21.0.13");
        let cut = fake_jdk(&installs, "temurin-17.0.21", "17.0.21");
        let marker = store.join(r"_mise\state\incomplete-installs\java\temurin-17.0.21");
        std::fs::create_dir_all(&marker).unwrap();
        std::fs::write(marker.join("incomplete"), b"").unwrap();
        let listed = || {
            let mut roots = HashSet::new();
            append_managed_roots(&LocalMachine, ToolKind::Java, store, &mut roots);
            roots
        };
        assert_eq!(listed(), HashSet::from([done.clone()]));
        // mise removes the marker when the install completes.
        std::fs::remove_file(marker.join("incomplete")).unwrap();
        assert_eq!(listed(), HashSet::from([done, cut]));
    }

    #[test]
    fn a_jdk_on_path_is_listed_with_its_release_version_and_effective() {
        let dir = tempfile::tempdir().unwrap();
        crate::whichcraft::persistence::use_test_data_dir(dir.path());
        let jdk = fake_jdk(dir.path(), "jdk-21", "21.0.1");
        let backend =
            MemBackend::new().with_user([("Path", leak(&jdk.join("bin").to_string_lossy()))]);
        let views = java_views(&backend, None);
        assert_eq!(views.len(), 1);
        assert!(views[0].effective);
        assert_eq!(views[0].installation.version, "21.0.1");
    }

    #[test]
    fn system_path_wins_over_user_for_the_effective_jdk() {
        let dir = tempfile::tempdir().unwrap();
        crate::whichcraft::persistence::use_test_data_dir(dir.path());
        let user_jdk = fake_jdk(dir.path(), "user", "22.0.0");
        let sys_jdk = fake_jdk(dir.path(), "system", "21.0.0");
        let backend = MemBackend::new()
            .with_user([("Path", leak(&user_jdk.join("bin").to_string_lossy()))])
            .with_system([("Path", leak(&sys_jdk.join("bin").to_string_lossy()))]);
        let views = java_views(&backend, Some(&user_jdk));
        assert_eq!(
            views
                .iter()
                .find(|v| v.effective)
                .unwrap()
                .installation
                .version,
            "21.0.0"
        );
        let user_view = views
            .iter()
            .find(|v| v.installation.root == user_jdk)
            .unwrap();
        assert!(!user_view.effective && user_view.selected);
        assert!(
            user_view.mismatch_reason.is_some(),
            "the selection is shadowed"
        );
    }

    #[test]
    fn jdks_are_found_where_installed_programs_registered_them() {
        let dir = tempfile::tempdir().unwrap();
        crate::whichcraft::persistence::use_test_data_dir(dir.path());
        // A vendor installer registered the JDK itself; an IDE registered its own folder.
        let corretto = fake_jdk(dir.path(), "corretto-21", "21.0.8");
        let studio = dir.path().join("Android Studio");
        let jbr = fake_jdk(&studio, "jbr", "25.0.4");
        let entry =
            |root: &Path, name: &str| crate::whichcraft::ports::installer_catalog::CatalogEntry {
                install_root: root.to_path_buf(),
                kind: InstallerKind::Msi,
                display_name: name.into(),
                uninstall_command: Some("uninstall.exe".into()),
            };
        let catalog = FakeInstallerCatalog {
            entries: vec![
                entry(&corretto, "Amazon Corretto 21"),
                entry(&studio, "Android Studio"),
            ],
            ..Default::default()
        };
        let views = list_tool_installations_with_options(
            &MemBackend::new(),
            &FileStore,
            &LocalMachine,
            &catalog,
            ToolKind::Java,
            None,
            ToolDiscoveryOptions {
                include_standard_locations: false,
            },
        )
        .unwrap();
        let kind_of = |root: &Path| {
            views
                .iter()
                .find(|v| v.installation.root == root)
                .map(|v| v.installer_kind.clone())
        };
        assert_eq!(views.len(), 2);
        assert_eq!(kind_of(&corretto), Some(InstallerKind::Msi));
        assert_eq!(kind_of(&jbr), Some(InstallerKind::Bundled));
    }

    /// The local machine, except for the environment variables a test sets.
    struct WithVars(Vec<(&'static str, String)>);
    impl Machine for WithVars {
        fn resolve_path(&self, path: &Path) -> Option<PathBuf> {
            LocalMachine.resolve_path(path)
        }
        fn probe(&self, tool: ToolKind, root: &Path, managed: bool) -> Option<ToolInstallation> {
            LocalMachine.probe(tool, root, managed)
        }
        fn dir_exists(&self, path: &str) -> bool {
            LocalMachine.dir_exists(path)
        }
        fn is_dir(&self, path: &Path) -> bool {
            path.is_dir()
        }
        fn is_file(&self, path: &Path) -> bool {
            path.is_file()
        }
        fn entries(&self, dir: &Path) -> Vec<PathBuf> {
            LocalMachine.entries(dir)
        }
        fn read_text(&self, path: &Path) -> Option<String> {
            LocalMachine.read_text(path)
        }
        fn is_reparse_point(&self, path: &Path) -> bool {
            LocalMachine.is_reparse_point(path)
        }
        fn env_var(&self, name: &str) -> Option<String> {
            self.0
                .iter()
                .find(|(k, _)| *k == name)
                .map(|(_, v)| v.clone())
        }
    }

    #[test]
    fn python_install_manager_interpreters_are_found_under_local_app_data() {
        let dir = tempfile::tempdir().unwrap();
        crate::whichcraft::persistence::use_test_data_dir(dir.path());
        let core = dir.path().join("Python").join("pythoncore-3.14-64");
        std::fs::create_dir_all(core.join("Lib")).unwrap();
        std::fs::write(core.join("python.exe"), b"").unwrap();
        // The bin folder only holds hard links and is not an installation of its own.
        std::fs::create_dir_all(dir.path().join("Python").join("bin")).unwrap();
        let machine = WithVars(vec![(
            "LOCALAPPDATA",
            dir.path().to_string_lossy().into_owned(),
        )]);
        let views = list_tool_installations_with_options(
            &MemBackend::new(),
            &crate::whichcraft::persistence::FileStore,
            &machine,
            &FakeInstallerCatalog::default(),
            ToolKind::Python,
            None,
            ToolDiscoveryOptions {
                include_standard_locations: true,
            },
        )
        .unwrap();
        assert_eq!(
            views
                .iter()
                .map(|v| v.installation.root.clone())
                .collect::<Vec<_>>(),
            vec![core]
        );
    }

    #[test]
    fn lists_node_from_user_path() {
        let dir = tempfile::tempdir().unwrap();
        crate::whichcraft::persistence::use_test_data_dir(dir.path());
        let node_root = dir.path().join("nodejs");
        std::fs::create_dir_all(&node_root).unwrap();
        std::fs::write(node_root.join("node.exe"), b"").unwrap();

        let path_val = leak(&node_root.to_string_lossy());
        let backend = MemBackend::new().with_user([(leak("Path"), path_val)]);
        let views = list_tool_installations_with_options(
            &backend,
            &FileStore,
            &LocalMachine,
            &FakeInstallerCatalog::default(),
            ToolKind::Node,
            None,
            ToolDiscoveryOptions {
                include_standard_locations: false,
            },
        )
        .unwrap();
        assert_eq!(views.len(), 1);
        assert!(views[0].available);
    }

    /// A Node version laid out the way mise installs it inside an install store.
    fn mise_node(store: &Path, version: &str) -> PathBuf {
        let root = store
            .join("_mise")
            .join("data")
            .join("installs")
            .join("node")
            .join(version);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("node.exe"), b"").unwrap();
        root
    }

    #[test]
    fn managed_installs_in_current_and_earlier_stores_are_listed() {
        let dir = tempfile::tempdir().unwrap();
        crate::whichcraft::persistence::use_test_data_dir(dir.path());
        let store_a = dir.path().join("store-a");
        let store_b = dir.path().join("store-b");
        let in_a = mise_node(&store_a, "22.23.4");

        let mut settings = crate::whichcraft::persistence::load_settings().unwrap();
        settings.install_store = store_a.clone();
        settings.switch_install_store(store_b.clone());
        crate::whichcraft::persistence::save_settings(&settings).unwrap();
        let in_b = mise_node(&store_b, "24.11.0");

        let views = list_tool_installations_with_options(
            &MemBackend::new(),
            &FileStore,
            &LocalMachine,
            &FakeInstallerCatalog::default(),
            ToolKind::Node,
            None,
            ToolDiscoveryOptions {
                include_standard_locations: false,
            },
        )
        .unwrap();
        let roots: Vec<&PathBuf> = views.iter().map(|v| &v.installation.root).collect();
        assert!(roots.contains(&&in_a) && roots.contains(&&in_b));
        assert!(views.iter().all(|v| v.installation.managed));
    }

    #[test]
    fn a_flutter_sdk_on_path_is_listed_and_effective() {
        let dir = tempfile::tempdir().unwrap();
        crate::whichcraft::persistence::use_test_data_dir(dir.path());
        let sdk = dir.path().join("flutter");
        std::fs::create_dir_all(sdk.join("bin").join("cache")).unwrap();
        std::fs::write(sdk.join("bin").join("flutter.bat"), b"").unwrap();
        std::fs::write(
            sdk.join("bin").join("cache").join("flutter.version.json"),
            r#"{"frameworkVersion":"3.32.4"}"#,
        )
        .unwrap();
        let backend =
            MemBackend::new().with_user([("Path", leak(&sdk.join("bin").to_string_lossy()))]);
        let views = list_tool_installations_with_options(
            &backend,
            &FileStore,
            &LocalMachine,
            &FakeInstallerCatalog::default(),
            ToolKind::Flutter,
            None,
            ToolDiscoveryOptions {
                include_standard_locations: false,
            },
        )
        .unwrap();
        assert_eq!(views.len(), 1);
        assert!(views[0].effective);
        assert_eq!(views[0].installation.version, "3.32.4");
    }

    /// Reads the real registry and disk (no writes) and prints what the survey machine has.
    /// Run with `cargo test contract_discovers -- --ignored --nocapture`.
    #[test]
    #[cfg(windows)]
    #[ignore = "contract: reads this machine's real environment"]
    fn contract_discovers_the_survey_machine_tools() {
        let dir = tempfile::tempdir().unwrap();
        crate::whichcraft::persistence::use_test_data_dir(dir.path());
        // D-6: Flutter at E:\Dev\flutter is only found once E:\Dev is a scan folder.
        let mut settings = crate::whichcraft::persistence::load_settings().unwrap();
        settings.scan_roots = vec![PathBuf::from("E:\\Dev")];
        crate::whichcraft::persistence::save_settings(&settings).unwrap();
        let backend = crate::env_backend::WinregBackend;
        for tool in [
            ToolKind::Java,
            ToolKind::Node,
            ToolKind::Python,
            ToolKind::Go,
            ToolKind::Flutter,
            ToolKind::Git,
        ] {
            for v in list_tool_installations(
                &backend,
                &FileStore,
                &LocalMachine,
                &FakeInstallerCatalog::default(),
                tool,
                None,
            )
            .unwrap()
            {
                println!(
                    "{tool:?}\t{} {}\teffective={}\t{:?}\t{}",
                    v.installation.vendor,
                    v.installation.version,
                    v.effective,
                    v.installer_kind,
                    v.installation.root.display()
                );
            }
        }
        let temurin = list_tool_installations(
            &backend,
            &FileStore,
            &LocalMachine,
            &FakeInstallerCatalog::default(),
            ToolKind::Java,
            None,
        )
        .unwrap()
        .into_iter()
        .filter(|v| v.installation.vendor == "Eclipse Adoptium")
        .count();
        assert!(
            temurin >= 4,
            "expected the 4 Temurin JDKs from the survey, found {temurin}"
        );
    }

    #[test]
    fn java_home_alone_is_enough_to_find_a_jdk() {
        let dir = tempfile::tempdir().unwrap();
        crate::whichcraft::persistence::use_test_data_dir(dir.path());
        let jdk = dir.path().join("jdk-21");
        std::fs::create_dir_all(jdk.join("bin")).unwrap();
        std::fs::write(jdk.join("bin").join("java.exe"), b"").unwrap();
        std::fs::write(
            jdk.join("release"),
            "IMPLEMENTOR=\"Eclipse Adoptium\"\nJAVA_VERSION=\"21.0.12\"\n",
        )
        .unwrap();
        let backend =
            MemBackend::new().with_system([(leak("JAVA_HOME"), leak(&jdk.to_string_lossy()))]);

        let views = list_tool_installations_with_options(
            &backend,
            &FileStore,
            &LocalMachine,
            &FakeInstallerCatalog::default(),
            ToolKind::Java,
            None,
            ToolDiscoveryOptions {
                include_standard_locations: false,
            },
        )
        .unwrap();
        assert_eq!(views.len(), 1);
        assert_eq!(views[0].installation.vendor, "Eclipse Adoptium");
        assert_eq!(views[0].installation.version, "21.0.12");
    }

    #[test]
    fn a_selected_installation_whose_folder_vanished_is_listed_as_unavailable() {
        let selection = crate::whichcraft::domain::selection::ToolSelection {
            tool: ToolKind::Node,
            root: "C:\\gone\\node20".into(),
            vendor: "Node.js".into(),
            version: "20.19.0".into(),
        };
        let views = with_missing_selection(Vec::new(), Some(&selection));
        assert_eq!(views.len(), 1);
        assert!(!views[0].available && views[0].selected);
        assert_eq!(views[0].installation.version, "20.19.0");
        // Still present on disk: listed once, as found.
        let again = with_missing_selection(views.clone(), Some(&selection));
        assert_eq!(again.len(), 1);
    }

    #[test]
    fn managed_installs_are_labelled_as_whichcraft_managed() {
        let dir = tempfile::tempdir().unwrap();
        crate::whichcraft::persistence::use_test_data_dir(dir.path());
        let store = dir.path().join("store");
        mise_node(&store, "22.23.4");
        let mut settings = crate::whichcraft::persistence::load_settings().unwrap();
        settings.install_store = store;
        crate::whichcraft::persistence::save_settings(&settings).unwrap();

        let views = list_tool_installations_with_options(
            &MemBackend::new(),
            &FileStore,
            &LocalMachine,
            &FakeInstallerCatalog::default(),
            ToolKind::Node,
            None,
            ToolDiscoveryOptions {
                include_standard_locations: false,
            },
        )
        .unwrap();
        assert_eq!(views[0].installer_kind, InstallerKind::ManagedByWhichcraft);
    }

    #[test]
    fn switching_back_and_forth_keeps_each_store_once() {
        let mut settings = crate::whichcraft::domain::settings::WhichcraftSettings {
            install_store: "C:\\a".into(),
            ..Default::default()
        };
        settings.switch_install_store("C:\\b".into());
        settings.switch_install_store("C:\\a".into());
        assert_eq!(settings.install_store, PathBuf::from("C:\\a"));
        assert_eq!(
            settings.all_install_stores(),
            vec![PathBuf::from("C:\\a"), PathBuf::from("C:\\b")]
        );
    }
}
