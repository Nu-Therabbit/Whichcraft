# Catalog page: browse the pinned registry

Status: resolved
Type: task
Spec: [Developer Tool Catalog and Managed Installations](../spec.md)
Prototype branch: `codex/mise-tools-prototype` (`9c0decc`), `page=install&nav=A&catalog=B`
Blocked by: 02, 03, 04, 07

## Outcome

**Catalog** sits directly below Developer tools and shows the pinned mise registry as the Browse B table. The table has search, capability filters, a result count, install status and an eligibility reason for each row. Install tool in the Developer tools header opens Catalog.

User stories: 1–11, 36 (Catalog side), 53–54. The spec is the source of truth.

## Acceptance

- Dependencies:
  - The Install tool button in the page header comes from ticket 02.
  - The installed count for each row comes from the integrated inventory plus ticket 07's generic inventory.
  - The "present only" runner mode comes from ticket 03.

  Shell tests use fakes for all of these.
- A Rust registry adapter runs `mise registry --json --hide-aliased` through the pinned runner in "present only" mode. It never installs anything and never downloads mise by itself.
- When the pinned mise is not on disk, Catalog shows the one-time download and its size, with a Download action that uses the existing download feedback. Offline or a failed download shows an error with Retry. An older mise is never used for the registry. Tests cover no mise while online, no mise while offline, and a mise present. The app service returns typed descriptors: short name, aliases, description, ordered backends, and the chosen backend with its eligibility.
- Eligibility follows the spec's v1 rules, using the core allowlist from ticket 04. Each disabled row names its reason category: other toolchain, unpinned plugin, unverified source, or not on this Windows target. Rows that install through an eligible alternative backend name that backend.
- The integrated rows (java, node, python, go, flutter) are labeled as integrated, and flutter resolves to the pinned vfox plugin. Git has no row.
- The table shows display name, description, capability, latest version and installed count or availability, plus a Versions action. Latest version shows the value from the bulk version index when it has one, the exact version once this session has fetched the tool's versions, and "Not checked" otherwise.
- Search matches short names and aliases and composes with the integrated and additional filters. The result count is shown, and an empty result has a clear action.
- `page=catalog` is routed, and `install=1` redirects to it. Search, filter and scroll survive a round trip to a version view (the view itself is ticket 06).
- Opening Catalog spawns only `mise registry`. A test proves that no `ls-remote` or `install` runs and that no mise download starts.
- The table has accessible headers, keyboard reach for every action, and labels in all six locales. Checked at 900×600 in both themes.
- Shell tests through `AppServices` use a fake registry. Rust tests cover registry parsing and eligibility for each backend family.

## Comments

- 2026-11-20: Registry adapter, eligibility, `page=catalog` routing, `install=1` redirect, `CatalogBrowser.tsx` and the download prompt are in place. Remaining: Rust tests for registry parsing and eligibility per backend family (`domain/catalog.rs` has no tests); tests for no-mise online vs offline and for "only `mise registry` spawns"; scroll-restore test; a visible "Integrated" label on the five integrated rows; and "Latest version" shows the bulk registry value before versions are fetched, where the ticket says "Not checked" (decide whether to change the ticket or the code).
- 2026-11-20: Added Rust tests for registry parsing and eligibility per backend family, a test that opening Catalog reads only the registry, an Integrated label on the five integrated rows, and a scroll-restore test. Code and tests are complete and pass. Still needs a person: the 900×600 and larger-window check in light and dark, which could not run because the web dev server has no Tauri runtime.
- 2026-11-20: Verified the native Windows Tauri Catalog and Versions view at 900×600 and 1200×760 in both themes. The pinned registry produced nine Installable rows and 1,013 All tools rows, with reasons visible for restricted entries. Java and Bun returned real release lists. The bulk Latest version value and per-tool lookup followed the behavior in the [Catalog guide](../../../docs/catalog.md).
