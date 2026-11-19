# Key managed installs by ManagedToolRef instead of ToolKind

Status: resolved
Type: task
Spec: [Developer Tool Catalog and Managed Installations](../spec.md) — Managed tool identity, Distribution and version identity

## Outcome

The install, list, uninstall and store-layout paths for Managed Installations take a `ManagedToolRef` (backend identifier plus an optional distribution) and an exact version token. They no longer take a `ToolKind`. This ticket is a refactor with no visible change, plus two fixes: the Java version token, and the mise process environment.

## Acceptance

- `ManagedToolRef` is a domain value. One domain function maps each installable `ToolKind` to its ref:
  - Java → `java`, with distribution `temurin` by default.
  - Node, Python and Go → `node`, `python` and `go`.
  - Flutter → `vfox:jdx/vfox-flutter`.
  - Git → none.
- `ToolManager` (`install`, `uninstall`, `download_size`, `list_remote`), `store_layout`, managed-root inventory and `UninstallMethod::Managed` use the ref. `mise_tool`, `mise_version`, `display_version` and the `ToolKind` match in `mise_installs_dir` collapse into that mapping.
- Every existing install resolves to the same directory and the same version token as before. Old journals, settings and profile pins read back unchanged.
- `list_remote` filters by the ref's distribution. Java keeps only `temurin`, as today. Python's default CPython distribution drops `pypy…` releases, which currently leak into the Python list. `install` refuses a version token outside the ref's distribution before mise runs. Tests cover a Python list containing `pypy3.10-7.3.x` and an attempt to install that token through the CPython ref.
- Version tokens are passed exactly. Only a bare Java version, one that starts with a digit, gains `temurin-`, so `zulu-21.0.5` stays `zulu-21.0.5`. A unit test covers this.
- `ProcessMiseRunner` does all of the following:
  - starts mise in `<store>\_mise`
  - sets `MISE_CEILING_PATHS` to that same directory
  - sets `MISE_SYSTEM_CONFIG_FILE` to `<store>\_mise\config\system.toml`, a file that is never created
  - removes every inherited `MISE_*` variable before setting the `mise_env` values
- A test proves that none of these reaches the command:
  - a system config file at the default location, or one named by an inherited `MISE_SYSTEM_CONFIG_FILE`
  - a `mise.toml` in a folder above the Install Store, which is the case the working directory alone does not stop
  - a `mise.toml` in the app's working directory
  - `MISE_BACKENDS_NODE` or another `MISE_*` variable in the parent environment
- `parse_ls` keeps only entries with `"installed": true`, so `install_path` readback never returns a version that is requested but missing.
- The runner gains a "present only" mode that fails with a typed "pinned mise not downloaded" error instead of calling `ensure_mise()`. Ticket 05 uses it.
- Detection, Selection, Effective Installation, Shell Resolution, Use and Tool Profiles still key on `ToolKind`.
- `cargo test` passes, including the application tests for multiple stores, inventory refresh and uninstall journaling. The fake tool manager and fake host use the ref too. The ignored mise contract tests still compile.

## Not in this ticket

Any generic (non-integrated) tool, UI, or new Java distribution.

## Comments

- 2026-11-20: Code is done (`domain/managed_tool.rs`, `mise/manager.rs`, fakes). Still missing: the isolation proof tests (default system config, inherited `MISE_SYSTEM_CONFIG_FILE`, `mise.toml` in the app working directory, inherited `MISE_BACKENDS_NODE`; only an ignored contract test covers the parent `mise.toml`), a test of the typed "pinned mise not downloaded" error, and a direct unit test that `zulu-21.0.5` passes through unchanged.
- 2026-11-20: Added tests: runner starts in the store with only store-owned `MISE_*` values (inherited ones removed in any case), the system config path points at a file inside the store, and `zulu-21.0.5` reaches mise unchanged. The parent `mise.toml` case stays in the ignored Windows contract test. The typed error is covered through the application path (offline listing and removal).
