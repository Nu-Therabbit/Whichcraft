//! The use cases end to end on fakes: no disk, no registry, no network, no UAC.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::app::App;
use crate::env_store::{EnvBackend, MemBackend};
use crate::error::WhichcraftError;
use crate::whichcraft::domain::catalog::{
    CatalogInstallRequest, CatalogInstallResult, RegistryEntry,
};
use crate::whichcraft::domain::managed_tool::ManagedToolRef;
use crate::whichcraft::domain::profiles::{ProfileToolPin, ToolProfile};
use crate::whichcraft::domain::selection::ToolSelection;
use crate::whichcraft::domain::settings::WhichcraftSettings;
use crate::whichcraft::domain::uninstall::{LeftoverFolder, UninstallOutcome};
use crate::whichcraft::domain::{InstallerKind, ToolInstallation, ToolKind};
use crate::whichcraft::fake::{
    CountingCatalogs, DeclinesUac, FakeInstallerCatalog, FakeInstallerLifecycle, FakeMachine,
    FakeOperationIds, FakeProcessRunner, FakeToolManagers, FakeTools, FakeUsageProbe,
    MachineUninstaller, MemStore, NoInstallerEntries, NoSdks,
};
use crate::whichcraft::ports::installer_catalog::{
    CatalogEntry, InstallerCatalog, InstallerCatalogSource,
};
use crate::whichcraft::ports::machine::Machine;
use crate::whichcraft::ports::uninstaller::{RunOutcome, Uninstaller};
use crate::whichcraft::ports::usage_probe::UsageReport;

const STORE: &str = r"C:\Users\me\AppData\Local\Whichcraft\installs";

struct World {
    app: App<MemBackend>,
    machine: Arc<FakeMachine>,
    tools: Arc<FakeTools>,
    processes: Arc<FakeProcessRunner>,
}

fn world(user_path: &'static str, confirmed: bool) -> World {
    let machine = Arc::new(FakeMachine::default());
    machine.set_var("USERPROFILE", r"C:\Users\me");
    let tools = FakeTools::with_machine(machine.clone());
    let processes = Arc::new(FakeProcessRunner::default());
    let store = MemStore::default();
    // Folders off PATH are found through a scan root, as on a real machine.
    *store.settings.lock().unwrap() = WhichcraftSettings {
        install_store: STORE.into(),
        install_store_confirmed: confirmed,
        scan_roots: vec![PathBuf::from(r"C:\nodes")],
        ..Default::default()
    };
    let app = App {
        env: MemBackend::new()
            .with_user([("Path", user_path)])
            .with_system([("PATHEXT", ".COM;.EXE;.BAT;.CMD")]),
        store: Box::new(store),
        machine: Box::new(machine.clone()),
        catalogs: Box::new(NoInstallerEntries),
        tools: Box::new(FakeToolManagers(tools.clone())),
        elevator: Box::new(DeclinesUac),
        usage: Box::new(FakeUsageProbe::default()),
        uninstaller: Box::new(MachineUninstaller(machine.clone())),
        sdk: Box::new(NoSdks),
        processes: Box::new(processes.clone()),
        ids: Box::new(FakeOperationIds::fixed(
            "apply-test-fixed-id",
            "uninstall-test-fixed-id",
            "2025-06-01T12:00:00+00:00",
        )),
        installer_lifecycle: Box::new(FakeInstallerLifecycle::ready("2025.3.6")),
    };
    World {
        app,
        machine,
        tools,
        processes,
    }
}

fn world_with_lifecycle(lifecycle: FakeInstallerLifecycle) -> World {
    let mut w = world(r"C:\u", true);
    w.app.installer_lifecycle = Box::new(lifecycle);
    w
}

fn node(version: &str, root: &str) -> ToolInstallation {
    ToolInstallation {
        tool: ToolKind::Node,
        vendor: "Node.js".into(),
        version: version.into(),
        root: root.into(),
        managed: false,
    }
}

fn user_path(app: &App<MemBackend>) -> String {
    app.env.read_user().unwrap()["Path"].value.clone()
}

#[test]
fn catalog_install_inventory_and_uninstall_keep_the_exact_store_and_release() {
    let w = world(r"C:\u", true);
    let store = Path::new(STORE);
    let install = |version: &str| {
        w.app.install_catalog(&CatalogInstallRequest {
            short: "bun".into(),
            distribution: None,
            version: version.into(),
            store: store.into(),
        })
    };
    w.tools
        .registry_entries
        .lock()
        .unwrap()
        .push(RegistryEntry {
            short: "bun".into(),
            backends: vec!["core:bun".into()],
            description: String::new(),
            aliases: vec![],
        });
    w.tools
        .generic_remote
        .lock()
        .unwrap()
        .insert("core:bun".into(), vec!["1.4.3".into(), "1.4.4".into()]);
    assert_eq!(
        w.app.catalog().unwrap().unwrap()[0]
            .tool_ref
            .as_ref()
            .unwrap()
            .backend,
        "core:bun"
    );
    assert!(install("latest").is_err());
    assert!(matches!(
        install("1.4.3").unwrap(),
        CatalogInstallResult::Installed { .. }
    ));
    assert!(matches!(
        install("1.4.3").unwrap(),
        CatalogInstallResult::AlreadyInstalled { .. }
    ));
    assert!(matches!(
        install("1.4.4").unwrap(),
        CatalogInstallResult::Installed { .. }
    ));
    let inventory = w.app.other_tools().unwrap().unwrap();
    assert_eq!(inventory.len(), 2);
    let mut settings = w.app.settings().unwrap();
    settings.install_store = PathBuf::from(r"C:\new-store");
    w.app.save_settings(settings).unwrap();
    assert_eq!(w.app.other_tools().unwrap().unwrap(), inventory);
    let target = &inventory[0];
    assert_eq!(
        w.app.uninstall_catalog(target).unwrap(),
        UninstallOutcome::Removed
    );
    assert!(matches!(
        w.app.uninstall_catalog(target).unwrap(),
        UninstallOutcome::Blocked { .. }
    ));
    assert_eq!(w.app.other_tools().unwrap().unwrap(), &inventory[1..]);
    let records = w.app.store.uninstall_records().unwrap();
    assert_eq!(records[0].installation.root(), &target.root);
    assert_eq!(records[0].outcome, Some(UninstallOutcome::Removed));
    assert_eq!(user_path(&w.app), r"C:\u");
}

#[test]
fn catalog_rejects_reparse_ancestors_and_missing_roots_on_listing_and_apply() {
    let w = world(r"C:\u", true);
    let store = PathBuf::from(STORE);
    let root = store.join(r"_mise\data\installs\bun\1.4.4");
    w.machine.add_directory(root.clone());
    let item = crate::whichcraft::domain::catalog::ManagedInstallation {
        tool_ref: crate::whichcraft::domain::catalog::generic_inventory_ref("bun").unwrap(),
        version: "1.4.4".into(),
        root: root.clone(),
        store,
    };
    w.tools.generic_installed.lock().unwrap().push(item.clone());
    assert_eq!(w.app.other_tools().unwrap().unwrap(), [item.clone()]);
    w.machine.add_reparse_point(root.parent().unwrap().into());
    w.tools
        .registry_entries
        .lock()
        .unwrap()
        .push(RegistryEntry {
            short: "bun".into(),
            backends: vec!["core:bun".into()],
            description: String::new(),
            aliases: vec![],
        });
    w.tools
        .generic_remote
        .lock()
        .unwrap()
        .insert("core:bun".into(), vec!["1.4.5".into()]);
    assert!(w
        .app
        .install_catalog(&CatalogInstallRequest {
            short: "bun".into(),
            distribution: None,
            version: "1.4.5".into(),
            store: item.store.clone(),
        })
        .is_err());
    assert_eq!(
        w.tools.generic_installed.lock().unwrap().as_slice(),
        &[item.clone()]
    );
    assert!(w.app.other_tools().unwrap().unwrap().is_empty());
    assert!(matches!(
        w.app.uninstall_catalog(&item).unwrap(),
        UninstallOutcome::Blocked { .. }
    ));
    w.machine.remove_tree(&root);
    assert!(w.app.other_tools().unwrap().unwrap().is_empty());
    assert!(w.app.store.uninstall_records().unwrap().is_empty());
}

#[test]
fn another_managed_jdk_distribution_never_receives_a_temurin_update() {
    let w = world(r"C:\u", true);
    w.tools.offer(ToolKind::Java, &["21.0.15"]);
    for (token, vendor) in [
        ("zulu-21.54.109.0", "Azul Systems, Inc."),
        ("temurin-21.0.13", "Eclipse Adoptium"),
    ] {
        w.machine.add_install(ToolInstallation {
            tool: ToolKind::Java,
            vendor: vendor.into(),
            version: "21.0.13".into(),
            root: Path::new(STORE)
                .join(r"_mise\data\installs\java")
                .join(token),
            managed: true,
        });
    }
    let updates = w.app.update_candidates(ToolKind::Java).unwrap();
    assert_eq!(updates.len(), 1);
    assert!(updates[0].root.ends_with("temurin-21.0.13"));
}

#[test]
fn plans_and_journals_use_injected_ids_and_timestamps() {
    let w = world(r"C:\u", true);
    w.machine.add_install(node("20.19.0", r"C:\nodes\node20"));
    let plan = w
        .app
        .plan_switch(ToolKind::Node, Path::new(r"C:\nodes\node20"))
        .unwrap();
    assert_eq!(plan.plan_id, "apply-test-fixed-id");
    w.app.apply(&plan, false).unwrap();
    let journal = w.app.store.journal("apply-test-fixed-id").unwrap();
    assert_eq!(journal.created_at, "2025-06-01T12:00:00+00:00");

    let cleanup = w.app.plan_path_cleanup().unwrap();
    assert_eq!(cleanup.inner.plan_id, "apply-test-fixed-id");
}

#[test]
fn switching_tools_writes_user_path_remembers_the_choice_and_undoes() {
    let w = world(r"C:\nodes\node20;C:\u", true);
    w.machine.add_install(node("20.19.0", r"C:\nodes\node20"));
    w.machine.add_install(node("22.23.4", r"C:\nodes\node22"));

    let listed = w.app.list_tools(ToolKind::Node).unwrap();
    assert_eq!(listed.len(), 2);
    assert!(
        listed
            .iter()
            .find(|v| v.installation.version == "20.19.0")
            .unwrap()
            .effective
    );

    let plan = w
        .app
        .plan_switch(ToolKind::Node, Path::new(r"C:\nodes\node22"))
        .unwrap();
    assert!(!w.app.apply(&plan, false).unwrap().stale);
    assert_eq!(
        user_path(&w.app),
        r"C:\nodes\node22;C:\u",
        "the old node leaves PATH with the switch"
    );
    assert_eq!(
        w.app.store.selection(ToolKind::Node).unwrap().unwrap().root,
        PathBuf::from(r"C:\nodes\node22")
    );
    let after = w.app.list_tools(ToolKind::Node).unwrap();
    let chosen = after
        .iter()
        .find(|v| v.installation.version == "22.23.4")
        .unwrap();
    assert!(chosen.effective && chosen.selected);

    w.app.undo().unwrap();
    assert_eq!(user_path(&w.app), r"C:\nodes\node20;C:\u");
}

#[test]
fn a_vanished_selection_is_still_listed_as_unavailable() {
    let w = world(r"C:\u", true);
    w.app
        .store
        .save_selection(&ToolSelection {
            tool: ToolKind::Node,
            root: r"C:\gone\node18".into(),
            vendor: "Node.js".into(),
            version: "18.20.0".into(),
        })
        .unwrap();
    let listed = w.app.list_tools(ToolKind::Node).unwrap();
    assert_eq!(listed.len(), 1);
    assert!(listed[0].selected && !listed[0].available);
}

#[test]
fn nothing_installs_until_the_install_folder_is_confirmed() {
    let w = world(r"C:\u", false);
    let err = w.app.install(ToolKind::Node, "22.24.0").unwrap_err();
    assert!(err.to_string().contains("Choose where"));
    assert!(w.tools.installed.lock().unwrap().is_empty());

    w.app
        .save_settings(WhichcraftSettings {
            install_store: STORE.into(),
            install_store_confirmed: true,
            ..Default::default()
        })
        .unwrap();
    let root = w.app.install(ToolKind::Node, "22.24.0").unwrap();
    assert!(root.starts_with(STORE));
    let listed = w.app.list_tools(ToolKind::Node).unwrap();
    assert!(listed
        .iter()
        .any(|v| v.installation.root == root && v.installation.managed));
}

#[test]
fn updating_installs_beside_the_old_version_and_plans_the_switch() {
    let w = world(r"C:\nodes\node22;C:\u", true);
    w.machine.add_install(node("22.13.0", r"C:\nodes\node22"));
    w.tools
        .offer(ToolKind::Node, &["22.13.0", "22.24.0", "24.1.0"]);

    let candidates = w.app.update_candidates(ToolKind::Node).unwrap();
    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0].latest, "22.24.0");

    let update = w.app.update(ToolKind::Node, "22.24.0").unwrap();
    assert!(update.installation.root.starts_with(STORE));
    w.app.apply(&update.plan, false).unwrap();
    let listed = w.app.list_tools(ToolKind::Node).unwrap();
    assert!(
        listed
            .iter()
            .find(|v| v.installation.version == "22.24.0")
            .unwrap()
            .effective
    );
    assert!(
        listed.iter().any(|v| v.installation.version == "22.13.0"),
        "the old version stays installed (P-1)"
    );
}

#[test]
fn a_profile_installs_what_it_misses_then_plans_one_switch() {
    let w = world(r"C:\u", true);
    w.tools.offer(ToolKind::Node, &["20.19.0", "22.23.4"]);
    w.tools
        .download_bytes
        .lock()
        .unwrap()
        .insert("20.19.0".into(), 30_000_000);
    let profile = ToolProfile {
        id: "a".into(),
        name: "Android work".into(),
        tools: vec![ProfileToolPin {
            tool: ToolKind::Node,
            vendor: "Node.js".into(),
            version: "20.19.0".into(),
            preferred_root: None,
        }],
    };

    let missing = w.app.profile_missing(&profile).unwrap();
    assert_eq!(missing[0].install_version.as_deref(), Some("20.19.0"));
    assert_eq!(missing[0].download_bytes, Some(30_000_000));

    w.app.install_missing(&profile).unwrap();
    assert!(w.app.profile_missing(&profile).unwrap().is_empty());
    let plan = w.app.plan_profile(&profile).unwrap();
    assert_eq!(plan.plan_id, "apply-test-fixed-id");
    assert!(plan.selected.root.starts_with(STORE));
}

#[test]
fn removing_a_managed_install_goes_through_its_store_and_is_journaled() {
    let w = world(r"C:\u", true);
    let root = w.app.install(ToolKind::Node, "22.24.0").unwrap();

    let plan = w.app.plan_uninstall(ToolKind::Node, &root).unwrap();
    assert!(!plan.needs_replacement);
    let outcome = w.app.uninstall(ToolKind::Node, &root, None).unwrap();
    assert_eq!(outcome, UninstallOutcome::Removed);
    assert!(w.app.list_tools(ToolKind::Node).unwrap().is_empty());
    let records = w.app.store.uninstall_records().unwrap();
    assert_eq!(records[0].id, "uninstall-test-fixed-id");
    assert_eq!(records[0].started_at, "2025-06-01T12:00:00+00:00");
    assert_eq!(records[0].outcome, Some(UninstallOutcome::Removed));
    assert!(w.app.unfinished_uninstalls().unwrap().is_empty());
}

#[test]
fn installs_and_uninstalls_read_the_installer_catalog_afresh() {
    let mut w = world(r"C:\u", true);
    let catalogs = Arc::new(CountingCatalogs::default());
    w.app.catalogs = Box::new(catalogs.clone());
    let count = || {
        catalogs
            .invalidations
            .load(std::sync::atomic::Ordering::SeqCst)
    };

    let root = w.app.install(ToolKind::Node, "22.24.0").unwrap();
    assert_eq!(count(), 1, "after an install");
    w.app.list_tools(ToolKind::Node).unwrap();
    assert_eq!(count(), 1, "listing reuses the snapshot");
    w.app.list_tools_with_refresh(ToolKind::Node, true).unwrap();
    assert_eq!(
        count(),
        2,
        "explicit Rescan bypasses a recent installer catalog"
    );
    w.app.list_tools(ToolKind::Node).unwrap();
    assert_eq!(
        count(),
        2,
        "the remaining tools reuse the refreshed snapshot"
    );
    w.app.uninstall(ToolKind::Node, &root, None).unwrap();
    assert!(
        count() >= 4,
        "before planning the removal and after it: {}",
        count()
    );
}

#[test]
fn a_folder_holding_another_tool_off_path_is_not_recycled() {
    use crate::whichcraft::domain::uninstall::UninstallMethod;
    let w = world(r"C:\jdk\bin;C:\u", true);
    let jdk = ToolInstallation {
        tool: ToolKind::Java,
        vendor: "Eclipse Adoptium".into(),
        version: "21.0.12".into(),
        root: r"C:\jdk".into(),
        managed: false,
    };
    w.machine.add_install(jdk.clone());
    w.machine.add_install(ToolInstallation {
        tool: ToolKind::Python,
        vendor: "Python".into(),
        version: "3.14.0".into(),
        root: r"C:\jdk\tools\python".into(),
        managed: false,
    });
    assert!(
        w.app.list_tools(ToolKind::Python).unwrap().is_empty(),
        "the inner Python is neither on PATH nor under a scan root"
    );

    let plan = w.app.plan_uninstall(ToolKind::Java, &jdk.root).unwrap();
    assert!(
        matches!(&plan.method, UninstallMethod::Refused { reason } if reason.contains(r"C:\jdk\tools\python")),
        "{:?}",
        plan.method
    );
}

#[test]
fn the_terminal_opens_in_the_home_folder_with_the_fresh_environment() {
    let w = world(r"C:\u", true);
    w.app.open_terminal().unwrap();
    let spawned = w.processes.spawned.lock().unwrap();
    assert_eq!(spawned[0].program, "wt.exe");
    assert_eq!(spawned[0].cwd, PathBuf::from(r"C:\Users\me"));
    drop(spawned);
    w.app.open_folder(Path::new(r"C:\Users\me")).unwrap();
    assert_eq!(
        *w.processes.opened.lock().unwrap(),
        vec![PathBuf::from(r"C:\Users\me")]
    );
}

#[test]
fn flutter_downloads_come_with_a_disk_estimate() {
    let w = world(r"C:\u", true);
    w.tools
        .download_bytes
        .lock()
        .unwrap()
        .insert("3.32.8".into(), 1_749_058_829);
    let size = w.app.download_size(ToolKind::Flutter, "3.32.8").unwrap();
    assert_eq!(size.download_bytes, Some(1_749_058_829));
    assert!(size.disk_bytes.unwrap() > 3_000_000_000);
    assert_eq!(
        w.app
            .download_size(ToolKind::Node, "22.24.0")
            .unwrap()
            .disk_bytes,
        None
    );
}

#[test]
fn mise_status_and_prepare_go_through_the_application_port() {
    let w = world_with_lifecycle(FakeInstallerLifecycle::needs_download(
        "2025.3.6",
        230_000_000,
    ));
    let status = w.app.mise_status().unwrap();
    assert!(!status.present);
    assert_eq!(status.download_bytes, 230_000_000);
    assert!(w.app.prepare_mise().unwrap());

    let offline = world_with_lifecycle(FakeInstallerLifecycle::offline());
    assert!(offline.app.mise_status().is_err());
    assert!(offline.app.prepare_mise().is_err());

    let failed = world_with_lifecycle(FakeInstallerLifecycle::prepare_fails("2025.3.6"));
    assert!(!failed.app.mise_status().unwrap().present);
    let err = failed.app.prepare_mise().unwrap_err();
    assert!(err.to_string().contains("checksum"));
}

#[test]
fn app_start_and_install_list_still_see_mise_when_it_is_ready() {
    let w = world_with_lifecycle(FakeInstallerLifecycle::ready("2025.3.6"));
    let status = w.app.mise_status().unwrap();
    assert!(status.present);
    assert!(!status.fetching);
    assert!(
        !w.app.prepare_mise().unwrap(),
        "nothing left to fetch when mise is already present"
    );

    w.tools.offer(ToolKind::Node, &["22.24.0", "24.1.0"]);
    let versions = w.app.remote_versions(ToolKind::Node).unwrap();
    assert_eq!(versions.len(), 2);
    let offered: Vec<_> = versions.iter().map(|v| v.version.as_str()).collect();
    assert!(offered.contains(&"22.24.0") && offered.contains(&"24.1.0"));
}

#[test]
fn the_sdk_inventory_reports_nothing_when_nothing_is_there() {
    let w = world(r"C:\u", true);
    let python = w.app.python_supplemental().unwrap();
    assert!(!python.launcher_installed && python.store_stub.is_none());
    assert!(w.app.msvc_inventory().instances.is_empty());
    assert_eq!(w.app.android_inventory().unwrap().sdk_root, None);
}

#[test]
fn a_legacy_python_pin_counts_only_with_root_evidence_in_review_and_repoint() {
    let w = world(r"C:\u", true);
    let python = |vendor: &str, root: &str| ToolInstallation {
        tool: ToolKind::Python,
        vendor: vendor.into(),
        version: "3.12.15".into(),
        root: root.into(),
        managed: false,
    };
    let cp = python("CPython", r"C:\nodes\cp");
    let py = python("PyPy", r"C:\nodes\py");
    w.machine.add_install(cp.clone());
    w.machine.add_install(py.clone());
    let pin = |root: Option<&str>| ProfileToolPin {
        tool: ToolKind::Python,
        vendor: "Python".into(),
        version: "3.12.15".into(),
        preferred_root: root.map(PathBuf::from),
    };
    let profile = |name: &str, root: Option<&str>| ToolProfile {
        id: name.into(),
        name: name.into(),
        tools: vec![pin(root)],
    };
    w.app
        .save_profiles(&[
            profile("on-cpython", Some(r"C:\nodes\cp")),
            profile("on-pypy", Some(r"C:\nodes\py")),
            profile("root-gone", Some(r"C:\nodes\gone")),
            profile("no-root", None),
        ])
        .unwrap();

    // The Uninstall review counts the evidenced pin and lists the others as "may refer".
    let plan = w.app.plan_uninstall(ToolKind::Python, &cp.root).unwrap();
    assert_eq!(plan.affected_profiles, ["on-cpython"]);
    assert_eq!(plan.possibly_affected_profiles, ["root-gone", "no-root"]);
    let plan = w.app.plan_uninstall(ToolKind::Python, &py.root).unwrap();
    assert_eq!(plan.affected_profiles, ["on-pypy"]);

    // An update moves only the evidenced pin, and writes the target's implementation as vendor.
    let updated = python("CPython", r"C:\nodes\cp2");
    assert_eq!(
        w.app.repoint_profiles(&cp, &updated).unwrap(),
        ["on-cpython"]
    );
    let saved = w.app.profiles().unwrap();
    assert_eq!(saved[0].tools[0].vendor, "CPython");
    assert_eq!(
        saved[0].tools[0].preferred_root.as_deref(),
        Some(Path::new(r"C:\nodes\cp2"))
    );
    assert_eq!(saved[1].tools[0].vendor, "Python");
    assert_eq!(
        saved[2].tools[0].preferred_root.as_deref(),
        Some(Path::new(r"C:\nodes\gone"))
    );
    assert_eq!(saved[3].tools[0].preferred_root, None);
}

fn bun_item(store: &str, version: &str) -> crate::whichcraft::domain::catalog::ManagedInstallation {
    crate::whichcraft::domain::catalog::ManagedInstallation {
        tool_ref: crate::whichcraft::domain::catalog::generic_inventory_ref("bun").unwrap(),
        version: version.into(),
        root: PathBuf::from(store).join(format!(r"_mise\data\installs\bun\{version}")),
        store: store.into(),
    }
}

#[test]
fn a_leftover_folder_that_mise_does_not_list_is_neither_shown_nor_removable() {
    let w = world(r"C:\u", true);
    // A failed or interrupted install left a folder; mise reports nothing for it.
    let leftover = bun_item(STORE, "1.4.9");
    w.machine.add_directory(leftover.root.clone());
    assert!(w.app.other_tools().unwrap().unwrap().is_empty());
    assert!(matches!(
        w.app.uninstall_catalog(&leftover).unwrap(),
        UninstallOutcome::Blocked { .. }
    ));
    assert!(w.app.store.uninstall_records().unwrap().is_empty());
    assert!(w.machine.is_dir(&leftover.root));
}

#[test]
fn a_root_deleted_between_listing_and_apply_is_refused_without_a_record() {
    let w = world(r"C:\u", true);
    let item = bun_item(STORE, "1.4.4");
    w.machine.add_directory(item.root.clone());
    w.tools.generic_installed.lock().unwrap().push(item.clone());
    assert_eq!(w.app.other_tools().unwrap().unwrap(), [item.clone()]);
    w.machine.remove_tree(&item.root);
    assert!(matches!(
        w.app.uninstall_catalog(&item).unwrap(),
        UninstallOutcome::Blocked { .. }
    ));
    assert!(w.app.store.uninstall_records().unwrap().is_empty());
}

#[test]
fn a_junction_at_the_leaf_or_any_parent_hides_and_blocks_the_installation() {
    let installs = format!(r"{STORE}\_mise\data\installs");
    let junctions = [
        format!(r"{installs}\bun\1.4.4"), // the install root itself
        format!(r"{installs}\bun"),       // the tool directory
        installs.clone(),                 // the installs directory
    ];
    for junction in junctions {
        let w = world(r"C:\u", true);
        let item = bun_item(STORE, "1.4.4");
        w.machine.add_directory(item.root.clone());
        w.tools.generic_installed.lock().unwrap().push(item.clone());
        w.machine.add_reparse_point(PathBuf::from(&junction));
        assert!(
            w.app.other_tools().unwrap().unwrap().is_empty(),
            "listed through a junction at {junction}"
        );
        assert!(
            matches!(
                w.app.uninstall_catalog(&item).unwrap(),
                UninstallOutcome::Blocked { .. }
            ),
            "removable through a junction at {junction}"
        );
        assert!(w.app.store.uninstall_records().unwrap().is_empty());
    }
}

#[test]
fn the_same_version_in_two_stores_is_removed_only_from_the_store_named() {
    let w = world(r"C:\u", true);
    let earlier = r"C:\old-store";
    // Switching stores keeps the one left behind listed.
    let mut settings = w.app.settings().unwrap();
    settings.install_store = PathBuf::from(earlier);
    w.app.save_settings(settings).unwrap();
    let mut settings = w.app.settings().unwrap();
    settings.install_store = PathBuf::from(STORE);
    w.app.save_settings(settings).unwrap();
    let current = bun_item(STORE, "1.4.4");
    let old = bun_item(earlier, "1.4.4");
    for item in [&current, &old] {
        w.machine.add_directory(item.root.clone());
        w.tools.generic_installed.lock().unwrap().push(item.clone());
    }
    assert_eq!(w.app.other_tools().unwrap().unwrap().len(), 2);
    assert_eq!(
        w.app.uninstall_catalog(&old).unwrap(),
        UninstallOutcome::Removed
    );
    assert_eq!(w.app.other_tools().unwrap().unwrap(), [current.clone()]);
    assert!(w.machine.is_dir(&current.root));
    assert!(!w.machine.is_dir(&old.root));
}

#[test]
fn an_interrupted_removal_is_reported_and_leaves_the_folder_alone() {
    let w = world(r"C:\u", true);
    let item = bun_item(STORE, "1.4.4");
    w.machine.add_directory(item.root.clone());
    w.tools.generic_installed.lock().unwrap().push(item.clone());
    *w.tools.keep_on_uninstall.lock().unwrap() = true;
    assert_eq!(
        w.app.uninstall_catalog(&item).unwrap(),
        UninstallOutcome::Incomplete {
            remaining: item.root.clone(),
            leftover: None,
        }
    );
    assert!(w.machine.is_dir(&item.root));
    let records = w.app.store.uninstall_records().unwrap();
    assert_eq!(records.len(), 1);
}

#[test]
fn offline_removal_is_refused_when_no_verified_mise_matches() {
    let w = world(r"C:\u", true);
    let item = bun_item(STORE, "1.4.4");
    w.machine.add_directory(item.root.clone());
    w.tools.generic_installed.lock().unwrap().push(item.clone());
    // With a pinned or matching older mise the target is listed and removable (other tests).
    *w.tools.inventory_unavailable.lock().unwrap() = true;
    assert_eq!(w.app.other_tools().unwrap(), None);
    let outcome = w.app.uninstall_catalog(&item).unwrap();
    assert!(
        matches!(&outcome, UninstallOutcome::Blocked { reason } if reason.contains("Download the pinned mise")),
        "{outcome:?}"
    );
    assert!(w.machine.is_dir(&item.root));
    assert!(w.app.store.uninstall_records().unwrap().is_empty());
}

#[test]
fn a_failed_catalog_install_changes_nothing() {
    let w = world(r"C:\u", true);
    w.tools
        .registry_entries
        .lock()
        .unwrap()
        .push(RegistryEntry {
            short: "bun".into(),
            backends: vec!["core:bun".into()],
            description: String::new(),
            aliases: vec![],
        });
    w.tools
        .generic_remote
        .lock()
        .unwrap()
        .insert("core:bun".into(), vec!["1.4.3".into()]);
    *w.tools.fail_install.lock().unwrap() = true;
    let request = CatalogInstallRequest {
        short: "bun".into(),
        distribution: None,
        version: "1.4.3".into(),
        store: Path::new(STORE).into(),
    };
    assert!(matches!(
        w.app.install_catalog(&request).unwrap(),
        CatalogInstallResult::Failed {
            reason: crate::error::MiseInstallFailure::Network,
            ..
        }
    ));
    assert!(w.app.other_tools().unwrap().unwrap().is_empty());
    assert_eq!(user_path(&w.app), r"C:\u");
    // A retry after the failure installs normally.
    *w.tools.fail_install.lock().unwrap() = false;
    assert!(matches!(
        w.app.install_catalog(&request).unwrap(),
        CatalogInstallResult::Installed { .. }
    ));
}

type Entries = Arc<std::sync::Mutex<Vec<CatalogEntry>>>;

struct SharedEntries(Entries);

impl InstallerCatalogSource for SharedEntries {
    fn load(&self) -> Result<Box<dyn InstallerCatalog>, WhichcraftError> {
        Ok(Box::new(FakeInstallerCatalog {
            entries: self.0.lock().unwrap().clone(),
            ..Default::default()
        }))
    }
}

/// A vendor uninstaller that finishes but leaves the folder, and may drop its uninstall entry.
struct LeavesFolder {
    machine: Arc<FakeMachine>,
    entries: Entries,
    unregisters: bool,
}

impl Uninstaller for LeavesFolder {
    fn run_uninstaller(&self, _: &str, _: &[String]) -> Result<RunOutcome, WhichcraftError> {
        if self.unregisters {
            self.entries.lock().unwrap().clear();
        }
        Ok(RunOutcome::Finished)
    }

    fn recycle_folder(&self, folder: &Path) -> Result<(), WhichcraftError> {
        self.machine.remove_tree(folder);
        Ok(())
    }

    fn uninstall_managed(
        &self,
        _: &Path,
        _: &ManagedToolRef,
        _: &str,
    ) -> Result<(), WhichcraftError> {
        unreachable!("not a managed installation")
    }
}

struct RecycleBinDenied;

impl Uninstaller for RecycleBinDenied {
    fn run_uninstaller(&self, _: &str, _: &[String]) -> Result<RunOutcome, WhichcraftError> {
        unreachable!("only recycles")
    }

    fn recycle_folder(&self, _: &Path) -> Result<(), WhichcraftError> {
        Err(WhichcraftError::InvalidInput("access denied".into()))
    }

    fn uninstall_managed(
        &self,
        _: &Path,
        _: &ManagedToolRef,
        _: &str,
    ) -> Result<(), WhichcraftError> {
        unreachable!("only recycles")
    }
}

const LEFT: &str = r"C:\nodes\v20";

fn world_with_leftover(unregisters: bool) -> World {
    let mut w = world(r"C:\u", true);
    w.machine.add_install(node("20.1.0", LEFT));
    let entries: Entries = Arc::new(std::sync::Mutex::new(vec![CatalogEntry {
        install_root: LEFT.into(),
        kind: InstallerKind::InnoSetup,
        display_name: "Node.js 20".into(),
        uninstall_command: Some(r"C:\nodes\unins.exe".into()),
    }]));
    w.app.catalogs = Box::new(SharedEntries(entries.clone()));
    w.app.uninstaller = Box::new(LeavesFolder {
        machine: w.machine.clone(),
        entries,
        unregisters,
    });
    w
}

fn leftover_of(outcome: UninstallOutcome) -> Option<LeftoverFolder> {
    match outcome {
        UninstallOutcome::Incomplete { leftover, .. } => leftover,
        other => panic!("not incomplete: {other:?}"),
    }
}

#[test]
fn a_folder_the_uninstaller_left_can_go_to_the_recycle_bin_once() {
    let w = world_with_leftover(true);
    let root = Path::new(LEFT);
    let outcome = w.app.uninstall(ToolKind::Node, root, None).unwrap();
    assert_eq!(leftover_of(outcome), Some(LeftoverFolder::Recyclable));
    assert_eq!(
        w.app.recycle_leftover(ToolKind::Node, root).unwrap(),
        UninstallOutcome::Removed
    );
    assert!(!w.machine.is_dir(root));
    // The newest record is now the recycling itself, so the folder is no longer a leftover.
    assert!(matches!(
        w.app.recycle_leftover(ToolKind::Node, root).unwrap(),
        UninstallOutcome::Blocked { .. }
    ));
}

#[test]
fn a_leftover_that_is_still_registered_is_not_recycled() {
    let w = world_with_leftover(false);
    let root = Path::new(LEFT);
    let outcome = w.app.uninstall(ToolKind::Node, root, None).unwrap();
    assert!(
        matches!(leftover_of(outcome), Some(LeftoverFolder::Refused { reason, retry: true }) if reason.contains("still registered"))
    );
    assert!(refusal(&w).0.contains("still registered"));
}

/// Why the folder was not recycled, and whether trying again is offered.
fn refusal(w: &World) -> (String, bool) {
    let outcome = w.app.recycle_leftover(ToolKind::Node, Path::new(LEFT));
    assert!(w.machine.is_dir(Path::new(LEFT)));
    match leftover_of(outcome.unwrap()) {
        Some(LeftoverFolder::Refused { reason, retry }) => (reason, retry),
        other => panic!("not refused: {other:?}"),
    }
}

#[test]
fn a_leftover_in_use_is_refused_until_it_is_free() {
    let mut w = world_with_leftover(true);
    let busy = || FakeUsageProbe {
        report: UsageReport {
            processes: vec!["node.exe (PID 7)".into()],
            folder_locked: false,
        },
    };
    let root = Path::new(LEFT);
    w.app.uninstall(ToolKind::Node, root, None).unwrap();
    w.app.usage = Box::new(busy());
    let (reason, retry) = refusal(&w);
    assert!(reason.contains("node.exe") && retry, "{reason}");
    w.app.usage = Box::new(FakeUsageProbe::default());
    assert_eq!(
        w.app.recycle_leftover(ToolKind::Node, root).unwrap(),
        UninstallOutcome::Removed
    );
}

#[test]
fn a_leftover_switched_back_to_is_not_recycled() {
    let mut w = world_with_leftover(true);
    w.app
        .uninstall(ToolKind::Node, Path::new(LEFT), None)
        .unwrap();
    w.app.env = MemBackend::new()
        .with_user([("Path", LEFT)])
        .with_system([("PATHEXT", ".COM;.EXE;.BAT;.CMD")]);
    let (reason, retry) = refusal(&w);
    assert!(reason.contains("on PATH again") && retry, "{reason}");
}

#[test]
fn a_leftover_that_became_something_else_is_not_recycled() {
    let w = world_with_leftover(true);
    let root = Path::new(LEFT);
    w.app.uninstall(ToolKind::Node, root, None).unwrap();
    w.machine.remove_tree(root);
    w.machine.add_install(node("22.0.0", LEFT));
    let (reason, retry) = refusal(&w);
    assert!(reason.contains("different installation") && !retry);
    w.machine.add_reparse_point(root.into());
    let (reason, retry) = refusal(&w);
    assert!(reason.contains("junction") && !retry, "{reason}");
}

#[test]
fn a_failed_move_to_the_recycle_bin_can_be_tried_again() {
    let mut w = world_with_leftover(true);
    let root = Path::new(LEFT);
    w.app.uninstall(ToolKind::Node, root, None).unwrap();
    // The failed attempt gets a record of its own, as it does outside tests.
    w.app.ids = Box::new(FakeOperationIds::fixed(
        "apply-test-later-id",
        "uninstall-test-later-id",
        "2025-06-01T12:01:00+00:00",
    ));
    let working = std::mem::replace(&mut w.app.uninstaller, Box::new(RecycleBinDenied));
    let (reason, retry) = refusal(&w);
    assert_eq!((reason.as_str(), retry), ("access denied", true));
    w.app.uninstaller = working;
    assert_eq!(
        w.app.recycle_leftover(ToolKind::Node, root).unwrap(),
        UninstallOutcome::Removed
    );
}

#[test]
fn a_folder_no_uninstaller_left_behind_is_never_recycled_as_a_leftover() {
    let w = world_with_leftover(true);
    assert!(matches!(
        w.app
            .recycle_leftover(ToolKind::Node, Path::new(LEFT))
            .unwrap(),
        UninstallOutcome::Blocked { .. }
    ));
    assert!(w.machine.is_dir(Path::new(LEFT)));
}
