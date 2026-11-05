# Catalog page: browse the pinned registry

Status: ready-for-agent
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
- The table shows display name, description, capability, latest version and installed count or availability, plus a Versions action. Latest version reads "Not checked" until this session has fetched the tool's versions.
- Search matches short names and aliases and composes with the integrated and additional filters. The result count is shown, and an empty result has a clear action.
- `page=catalog` is routed, and `install=1` redirects to it. Search, filter and scroll survive a round trip to a version view (the view itself is ticket 06).
- Opening Catalog spawns only `mise registry`. A test proves that no `ls-remote` or `install` runs and that no mise download starts.
- The table has accessible headers, keyboard reach for every action, and labels in all six locales. Checked at 900×600 in both themes.
- Shell tests through `AppServices` use a fake registry. Rust tests cover registry parsing and eligibility for each backend family.

## Comments
