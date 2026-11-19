# Other tools inventory and exact uninstall

Status: resolved
Type: task
Spec: [Developer Tool Catalog and Managed Installations](../spec.md) — Durable inventory, Specific uninstall
Blocked by: 03, 04

## Outcome

Developer tools gains **Other tools**: a compact row for each generic Managed Installation in the current and earlier Install Stores, read back through mise. Each row can be uninstalled after a review of the exact target.

User stories: 34–42, 36 (inventory side). The spec is the source of truth.

## Acceptance

- Inventory runs `mise ls --json` for each store through the maintenance runner. It keeps entries that are not integrated tools, that mise reports with `"installed": true`, whose install root exists as a directory, and whose `install_path` meets the generic Installation Root rule: the fully resolved path lies inside the resolved `<store>\_mise\data\installs\`, and no component from the store root down to the install root is a reparse point. Uninstall checks the same rule again at apply time. It never imports the user's own mise. If no verified mise is on disk, the section says so.
- Rows show display name, version, backend, and the store or location when two rows would otherwise look the same. Each row has only the actions its capability supports: Uninstall and Open folder, with no Use, profile or update.
- Uninstall opens the existing review style for one exact installation. At apply time it revalidates ownership, store membership and identity, and it refuses a stale, ambiguous or external target. It removes through the owning store's runner, journals with the existing uninstall journal, and reads back.
- The offline fallback is used only when the older mise lists the exact target. Otherwise the uninstall is refused, with a "download the pinned mise" reason.
- Sibling versions, other stores, unrelated files, Tool Profiles and the Windows environment are untouched. An interrupted or unverifiable removal is reported as such, and no guessed path is deleted.
- The list survives a restart and refreshes after install and uninstall.
- Application tests use fakes and cover an entry with `installed: false` whose path is inside the store, a leftover folder from a failed install, and a root deleted between listing and apply. None of these is listed, and an uninstall against them is refused. The tests also cover a junction at the tool directory, at a parent directory and at the leaf, each pointing outside the store (all three are neither listed nor removable). They also cover a new store, an earlier store, two installations with the same version label, a stale target, interrupted removal, offline removal with and without a matching older mise, and unaffected neighbours. Shell tests cover the section, review, outcome and focus.

## Comments

- 2026-11-20: Inventory, the Installation Root rule (`application/catalog.rs` `owned_root`), exact uninstall with revalidation and journaling, the offline fallback and the Other tools UI are implemented. Missing application tests: `installed:false` inside the store, a leftover folder from a failed install, uninstall after the root is deleted, junctions at the parent and leaf (only the tool directory is covered), two installs with the same version label, interrupted removal, and offline removal without a matching older mise. No focus assertion after uninstall.
- 2026-11-20: Added application tests for a leftover folder, a root deleted before apply, junctions at the leaf, tool directory and installs directory, the same version in two stores, interrupted removal and offline refusal, plus a manager test that `installed: false` rows are skipped, and a focus assertion after uninstall. Hardened `generic_inventory_ref` to reject `..` segments.
