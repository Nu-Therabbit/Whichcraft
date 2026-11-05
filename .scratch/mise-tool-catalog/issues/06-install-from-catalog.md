# Versions C picker and install from Catalog

Status: ready-for-agent
Type: task
Spec: [Developer Tool Catalog and Managed Installations](../spec.md)
Prototype branch: `codex/mise-tools-prototype` (`9c0decc`), `catalog=B&versions=C&catalogTool=java`
Blocked by: 03, 05, 07

## Outcome

Choosing Versions on a Catalog row opens the Versions C view, which identifies the tool and backend and shows full versions as filterable tiles. A summary covers the tool, version, Install Store and any known sizes. Confirming installs a Managed Installation for an integrated or generic tool without changing the Selection. The result offers **View installation**.

User stories: 12, 13, 18–29, 33. Distribution control is ticket 08. The spec is the source of truth.

## Acceptance

- `page=catalog&tool=<short>` opens the view. Back to Catalog and browser Back both restore search, filter, scroll and focus.
- Versions load on demand through `list_remote` for the resolved `ManagedToolRef`. Loading, empty, error-with-retry and "not on this Windows target" states follow ticket 04's findings. A response for a previous tool or request is discarded.
- Version lists come from the distribution-filtered adapter in ticket 03. Python shows CPython releases only, and no `pypy…` tile appears in Catalog or in the tool-sheet picker until ticket 08 enables PyPy. A shell test covers both entry points.
- Tiles keep full version text, including build suffixes. Filtering uses the normal UI typeface.
- The summary shows sizes only when known. Otherwise it explains that the size is unknown, and it explains the first mise download when that is still due.
- First use goes through the existing Install Store confirmation. Install requests are serialized and duplicate submission is blocked.
- A version already installed in the active store, matched by ref, exact token and store, is marked installed and links to the installation instead of offering Install.
- For aqua tools, the view checks the checksum feature once when it opens, and Install stays disabled without it. Tiles read as "listed by mise", and the summary says the Windows build is checked during install. Nothing claims Windows support before an install succeeds.
- Install failures are classified with the signals from ticket 04: no Windows x64 build, checksum missing or mismatched, network, and other with mise's message. A release found to have no Windows build is marked on its tile for the session. Tests cover each class.
- Install uses the pinned runner and the full backend identifier. It reads back the inventory, never applies a Selection, and never touches PATH or shims. Failure stays in the view with Retry.
- View installation goes to the integrated tool sheet, or to the tool's entry in Other tools (ticket 07).
- Application tests cover a generic tool, two versions side by side, a duplicate, failure, and unchanged Selection and environment. Shell tests cover the flow, the request race and focus.

## Comments
