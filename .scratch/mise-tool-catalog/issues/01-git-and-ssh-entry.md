# One Git & SSH entry with Git config and SSH tabs

Status: resolved
Type: task
Spec: [Developer Tool Catalog and Managed Installations](../spec.md)
Prototype branch: `codex/mise-tools-prototype` (`9c0decc`), `page=install&nav=A`

## Outcome

The two sidebar entries, Git config and SSH, become one **Git & SSH** destination with two tabs. Both tabs share one repository choice, while each tab keeps its own executable control. Every existing entry point lands on the right tab.

User stories: 46–50, 52 (labels for this entry), 53–54 (for this page). The spec is the source of truth for behavior. This ticket only bounds the slice.

## Acceptance

- `ShellPage` replaces `git-config` and `ssh` with `git-ssh`, and the tab is read from `tab=git|ssh`, defaulting to `git`. The old `page=git-config` and `page=ssh` URLs open the matching tab.
- The Repository Context chosen in one tab is the one shown in the other. The Git executable and SSH client choices stay separate and explicit.
- Drafts, request bindings, tooltips and review dialogs belong to their tab and Repository Context. Switching tabs never shows the other tab's editor or diff, and a late response from the other tab is ignored.
- Configure Git on the Git tool sheet opens `tab=git`.
- The entry and tab labels are in all six main locale files. The workspace bodies stay in `configuration.en.json`.
- The tabs follow the existing tab pattern, with roving focus and visible focus, and they work at 900×600 in light and dark.
- The existing Git/SSH inspection, edit, preview, Apply, Undo and recovery regressions pass unchanged except for navigation. New shell tests cover shared repository context, separate executables, tab-scoped drafts, the Configure Git link and old-URL redirects.

## Not in this ticket

Any other navigation change (ticket 02) or a change to configuration behavior (ADR-0007).

## Comments

- 2026-11-20: Implementation is done (`shellNavigation.ts`, `ShellConfigurationWorkspace.tsx`, locales). Still missing shell tests for: old `page=git-config` / `page=ssh` URL redirects, shared Repository Context across tabs, and separate Git and SSH executables. Tab-scoped drafts, late responses and Configure Git are tested.
- 2026-11-20: Added `shellNavigation.test.ts` (old URL redirects, tab default) and a shell test for the shared Repository Context with separate Git and SSH executables. Code and tests are complete and pass. Still needs a person: the 900×600 and larger-window check in light and dark, which could not run because the web dev server has no Tauri runtime.
- 2026-11-20: Verified the shared Git & SSH entry in the native Windows Tauri app at 900×600 and 1200×760 in light and dark. Both tabs loaded their real configuration, the repository and executable/client controls fit, and Left Arrow moved from SSH to Git config with visible focus at the minimum size.
