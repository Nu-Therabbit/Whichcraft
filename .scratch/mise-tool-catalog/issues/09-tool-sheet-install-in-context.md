# Install another version from the tool sheet

Status: resolved
Type: task
Spec: [Developer Tool Catalog and Managed Installations](../spec.md)
Blocked by: 01, 02, 06

## Outcome

**Install another version** on an integrated tool sheet opens the Versions C picker as a dialog over that sheet, already resolved to that tool. Success and cancel both return to the same sheet, with the inventory read back. Use stays a separate action. The old install view is removed.

User stories: 30–32. The spec is the source of truth.

## Acceptance

- The picker dialog reuses the ticket 06 view, plus the ticket 08 distribution control when that has landed. It adds no history entry.
- On success the dialog closes and the sheet shows the new installation without being selected. On cancel the sheet is unchanged. On failure the dialog stays open with Retry.
- Use → review → Apply → Undo behave as today.
- `ShellInstallView`, the `installOpen` navigation state and their tests are removed or replaced, and no caller remains. Install tool in the page header opens Catalog.
- User-facing docs (README and in-app help) say where Catalog, Other tools, Git & SSH and About live, and which tools can be switched.
- A final pass at 900×600 and a larger window, in both themes, covers Catalog, the version view, the sheet dialog, Other tools and Git & SSH.
- Shell tests cover sheet-context success, cancel and failure, and that Use stays explicit.

## Comments

- 2026-11-20: The picker dialog over the sheet, removal of `ShellInstallView` and `installOpen`, Install tool → Catalog, and the README text are done. Missing: a cancel test for the dialog, a test that Use stays a separate explicit action, and the manual 900×600 final pass over all new pages.
- 2026-11-20: Added a cancel test and a test that Use stays explicit after an install. Code and tests are complete and pass. Still needs a person: the 900×600 and larger-window check in light and dark, which could not run because the web dev server has no Tauri runtime.
- 2026-11-20: Verified Catalog, Versions, the Java Tool Sheet dialog, the Other tools empty state, and Git & SSH in the native Windows Tauri app at 900×600 and 1200×760 in both themes. At the minimum size the installation summary and store confirmation were reachable by scrolling the dialog. Escape returned to the same Tool Sheet and restored focus to Install another version. The automated shell tests cover successful installation, failed installation with Retry, inventory readback, and explicit Use. The native UI pass stopped before installing a release.
