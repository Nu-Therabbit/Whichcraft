# Versions C picker and install from Catalog

Status: resolved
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
- Version lists come from the distribution-filtered adapter in ticket 03. Python lists CPython releases by default, and the distribution control from ticket 08 switches to PyPy. The Rust filter test from ticket 03 covers the list, and the same picker serves both entry points.
- Tiles keep full version text, including build suffixes. Filtering uses the normal UI typeface.
- The summary shows sizes only when known. Otherwise it explains that the size is unknown, and the first mise download is explained by the Catalog engine prompt, since install never downloads mise.
- First use goes through the existing Install Store confirmation. Install requests are serialized and duplicate submission is blocked.
- A version already installed in the active store, matched by ref, exact token and store, is marked installed and links to the installation instead of offering Install.
- Aqua rows show an unverified-source reason. Qualification found a release without a published checksum that installed successfully, so Catalog has no Aqua install action in v1.
- Install failures are classified with the signals from ticket 04: no Windows x64 build, checksum missing or mismatched, network, and other with mise's message. A release found to have no Windows build is marked on its tile for the session. Tests cover each class.
- Install uses the pinned runner and the full backend identifier. It reads back the inventory, never applies a Selection, and never touches PATH or shims. Failure stays in the view with Retry.
- View installation goes to the integrated tool sheet, or to the tool's entry in Other tools (ticket 07).
- Application tests cover a generic tool, two versions side by side, a duplicate, failure, and unchanged Selection and environment. Shell tests cover the flow, the request race and focus.

## Comments

- 2026-11-20: Versions picker, install flow, installed marking, failure classes, request-race discard and View installation are implemented and tested. Remaining: the summary does not explain the first mise download; no application test for a failed install; no duplicate-submission or focus test. PyPy is already offered (`domain/catalog.rs` lists `cpython` and `pypy`), which this ticket says should wait for ticket 08, so that wording is now out of date.
- 2026-11-20: Added a duplicate-submission test and an application test for a classified install failure that changes nothing. The first mise download is explained by the engine prompt on Catalog, because install never downloads mise itself.
