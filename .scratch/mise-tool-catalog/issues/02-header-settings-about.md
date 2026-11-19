# Header, Settings → About and Developer tools page commands

Status: resolved
Type: task
Spec: [Developer Tool Catalog and Managed Installations](../spec.md)
Prototype branch: `codex/mise-tools-prototype` (`9c0decc`), `nav=A`

## Outcome

The shell matches navigation A outside Catalog. The app header holds only language and the update notice. Settings gains About with Source and Licenses. The Developer tools page header holds its own commands, and the per-tool sidebar section is called Quick access.

User stories: 43, 44, 45, 51, 52 (labels for these places). The spec is the source of truth.

## Acceptance

- `ShellAppHeaderActions` keeps the language control and update notice. The theme toggle, Source and Licenses are removed from it.
- Settings shows Appearance, which already has the theme control, and a new **About** section. About has Source, which opens the repository URL through `platform.openUrl`, and Licenses, which opens the existing licenses dialog.
- The Developer tools page header has Open terminal, Rescan and Install tool, with the same availability, disabled and progress states as today. Install tool still opens the current install view until ticket 05 points it at Catalog.
- The collapsible per-tool sidebar section is labeled **Quick access** and still lists only the integrated tools. Tool profiles, Environment and Settings stay separate destinations.
- All new labels are in the six main locale files.
- Shell tests cover the header contents, the About links and Licenses dialog, the moved page commands, and Quick access fold/unfold with the open-tool hint. `desktopShellHeaderParity` is updated to the new contract.
- Checked at 900×600 and a larger window, in light and dark.

## Not in this ticket

The Catalog sidebar entry (ticket 05) and the Git & SSH merge (ticket 01).

## Comments

- 2026-11-20: Checked against the working tree. Header, Settings → About, page-header commands and Quick access are in place (`ShellAppHeaderActions.tsx`, `ShellSettingsView.tsx`, `ShellToolsPage.tsx`, `ShellSidebar.tsx`), with tests in `desktopShellHeaderParity.test.tsx` and `desktopShell.test.tsx`. The 900×600 light/dark check is manual and was not re-run.
- 2026-11-20: Code and tests are complete and pass. Still needs a person: the 900×600 and larger-window check in light and dark, which could not run because the web dev server has no Tauri runtime.
- 2026-11-20: Verified the header, Developer tools commands, Quick access, and Settings → About in the native Windows Tauri app at 900×600 and 1200×760 in both themes. Install tool opened Catalog, collapsing Quick access showed the open Java sheet hint, and Licenses opened from About and restored focus on Escape.
