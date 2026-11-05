# Install another version from the tool sheet

Status: ready-for-agent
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
