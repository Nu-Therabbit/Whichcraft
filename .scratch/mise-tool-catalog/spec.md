# Developer Tool Catalog and Managed Installations

Status: resolved
Type: spec
Date: 2026-11-05

> This spec records the original implementation contract. The [current Catalog guide](../../docs/catalog.md) covers the revised filters, Latest version source, and Developer tools command placement.

## Problem Statement

The desktop shell currently offers remote versions for a fixed set of Developer Tools. A developer can add a version of an existing tool, but cannot browse the wider mise registry and determine which tools Whichcraft can install and manage on Windows. The Java version list currently shows Temurin builds without an explicit distribution choice.

The developer needs to distinguish installing a tool from making a Tool Installation the Selection for Windows. A tool such as Bun or jq can be useful even when Whichcraft has no Windows switching integration for it. Once installed, it needs to appear in the inventory with a way to remove that specific Managed Installation. When adding a version of Java from its tool sheet, the developer needs to return to that sheet and see the newly installed version.

The developer selected navigation A with the menu named **Catalog**, **Browse B** for the comparison table, and **Versions C** for the version tiles. The selected prototype also shows where installed tools, Git and SSH settings, and product information belong in the desktop shell.

## Solution

Add **Catalog** directly below Developer tools in the sidebar. Present the pinned mise registry in a searchable table with capability filters, version information when known, installation status, and a Versions action. The version view identifies the tool and distribution, presents full versions as selectable tiles, and summarizes the installation before the user confirms it.

Keep the existing integrated tool cards and their tool sheets. A tool-specific **Install another version** action opens the version picker in the context of that sheet. Installation adds a version and returns the user to the sheet. **Use** remains the separate action that reviews and applies a Windows Selection. Developer tools also gains **Other tools** for Managed Installations that Whichcraft can install and uninstall without Windows version switching. The Catalog result provides a way to find the new installation in Developer tools.

Use the rest of the selected navigation A. Combine the Git config and SSH entry points into **Git & SSH** with separate tabs and a shared repository choice. Keep the existing Git executable and SSH client controls distinct. Move Source and Licenses into **Settings → About**. Put the Developer tools commands in its header and keep the per-tool sidebar links under **Quick access**.

## User Stories

1. As a developer, I want a Catalog entry beside Developer tools, so that I can find tools I can install without searching through my existing installations.
2. As a developer, I want Install tool to open Catalog, so that I can start discovery from Developer tools.
3. As a developer, I want a comparison table of tools from the pinned mise registry, so that I can scan a larger catalog than the current tool picker.
4. As a developer, I want the table to show the tool, capability, latest known version and installation status, so that I can compare choices before opening the picker.
5. As a developer, I want to search by tool name or alias, so that I can find a tool by the name I already know.
6. As a developer, I want to filter the table to integrated toolchains or additional mise tools, so that I can narrow the list by what I need to do.
7. As a developer, I want a result count and a way to clear empty search results, so that I can recover from an overly narrow filter.
8. As a developer, I want to see which tools are already installed, so that I can tell whether I am adding a tool or another version.
9. As a developer, I want an explanation when a registry entry cannot be installed on this Windows target, so that I know why installation is unavailable.
10. As a developer, I want unavailable and unknown catalog metadata identified clearly, so that I can distinguish a failed lookup from a missing version or unsupported build.
11. As a developer, I want to browse the Catalog without checking versions for every tool, so that opening the table is responsive.
12. As a developer, I want to open the versions for the tool I chose, so that I can inspect its available releases without losing my place in Catalog.
13. As a developer, I want Back to Catalog to restore my search, filters and scroll position, so that I can compare several tools in succession.
14. As a developer, I want a distribution picker for tools with supported alternatives, so that I can choose the provider I need before picking a version.
15. As a Java developer, I want to choose a supported JDK distribution and see its full versions, so that I can install the correct vendor build.
16. As a Python developer, I want to distinguish the supported interpreter distributions, so that I can choose a compatible implementation and release.
17. As a developer, I want a distribution change to clear a version selected for the previous distribution, so that I do not install a different build from the one I intended.
18. As a developer, I want to filter and select full versions from tiles, so that I can pick a precise release.
19. As a developer, I want version text to retain meaningful build suffixes, so that similar releases can be distinguished.
20. As a developer, I want a selected tile and a summary showing the tool, distribution, full version and Install Store, so that I can check the installation before confirming it.
21. As a developer, I want download and disk sizes when they are known, so that I can judge the cost of an installation.
22. As a developer, I want unknown sizes and the first mise download explained, so that I know what the app can estimate and what it must fetch.
23. As a developer, I want to confirm or choose the Install Store on first use, so that I control where Whichcraft keeps Managed Installations.
24. As a developer, I want clear loading, empty, error and retry states for versions, so that I can recover when remote metadata is unavailable.
25. As a developer, I want the picker to show only results for my current tool and distribution, so that a late response cannot replace my selection.
26. As a developer, I want installation progress and a clear completion or failure result, so that I can tell when the tool is ready.
27. As a developer, I want an already installed build identified before confirming, so that I do not create a duplicate in the same Install Store.
28. As a developer, I want to add an exact version beside another version, so that both installations remain available.
29. As a developer, I want installing a version to preserve my Selection and Effective Installation, so that new shells keep working as before until I choose Use.
30. As a developer, I want Install another version in a tool sheet to open that tool's picker directly, so that I can add a version in context.
31. As a developer, I want success and cancel to return me to the same tool sheet, so that I can continue without browser Back.
32. As a developer, I want the original Use, review, Apply and Undo flow for integrated tools, so that I can switch versions as I do today.
33. As a developer, I want an installation result to offer View installation, so that I can find the tool in Developer tools immediately.
34. As a developer, I want additional mise Managed Installations listed under Other tools, so that I can find Bun, jq or another supported tool after installation.
35. As a developer, I want Other tools to show a row for each Managed Installation and distinguish otherwise similar versions, so that I can select an exact installation.
36. As a developer, I want the actions on each tool to reflect its capabilities, so that I can tell which tools support Windows switching and Tool Profiles.
37. As a developer, I want the inventory to include Whichcraft installations from earlier Install Stores, so that changing the store does not hide my existing tools.
38. As a developer, I want the inventory to reflect a completed install or uninstall and survive restarting the app, so that it agrees with what is on disk.
39. As a developer, I want a confirmation showing the exact installation targeted for Uninstall, so that I can verify the version and location before removing it.
40. As a developer, I want uninstalling one version to preserve sibling versions and external installations, so that I can remove an unused version safely.
41. As a developer, I want to uninstall a Managed Installation when offline using the existing verified mise fallback, so that removal is available during an engine download or network outage.
42. As a developer, I want an interrupted or unsuccessful removal explained after readback, so that I know whether the installation remains and what recovery is available.
43. As a developer, I want Open terminal, Rescan and Install tool in the Developer tools header, so that I can find commands for that page together.
44. As a developer, I want the collapsible Quick access links, so that I can open a known tool sheet directly.
45. As a developer, I want Tool profiles and Environment as separate destinations, so that each workflow remains easy to find.
46. As a developer, I want one Git & SSH entry with Git config and SSH tabs, so that I can inspect the two parts of a repository's configuration from one place.
47. As a developer, I want the repository choice to carry between Git config and SSH, so that both tabs use the intended Repository Context.
48. As a developer, I want separate Git executable and SSH client choices, so that I can inspect the correct executable in each tab.
49. As a developer, I want an edit draft and review to appear only in the tab that owns it, so that switching tabs does not present the wrong editor or diff.
50. As a developer, I want the Git tool sheet to open the Git config tab, so that I can move directly from its Tool Installations to its configuration.
51. As a developer, I want Theme, Source and Licenses in Settings, with Source and Licenses under About, so that I can find product information and appearance preferences together.
52. As a developer, I want to change the app language from the header and read the new navigation labels in my supported language, so that the new pages fit the rest of the app.
53. As a keyboard user, I want to navigate table actions, filters, tiles, tabs and dialogs with visible focus, so that I can complete the installation and management flows without a mouse.
54. As a developer on a small window, I want readable status and reachable actions in light and dark themes, so that I can use Catalog and the picker at the supported minimum size.

## Implementation Decisions

- **Selected layouts.** Use navigation A with the accepted Catalog label, Browse B as the table, and Versions C as tiles with a confirmation summary. Catalog is a full desktop-shell destination. Retain the existing visual system, tool logos, semantic theme colors, original integrated tool cards, tool sheets and Tool Profile behavior. Prototype comparison controls and sample data are design references.
- **Catalog source.** Read rows from `mise registry --json --hide-aliased` run by the pinned mise in the isolated environment. Each row has `short`, `backends` (in mise's preference order), `description`, and optionally `bins`, `aliases` and `url`. It has no version or operating-system data. Search matches `short` and `aliases`. The table represents the registry rather than a fixed list copied from the prototype.
- **Integrated rows.** The registry rows `java`, `node`, `python` and `go` are the integrated tools. `flutter` is the integrated Flutter tool and keeps the pinned `vfox:jdx/vfox-flutter` plugin, even though the registry now lists `http:flutter` first. Git has no registry row and keeps its current discovery and switch flow. Every other row is an additional mise tool.
- **Backend eligibility (v1).** Install is enabled only through these backends:
  - `core:` tools listed in the [qualification allowlist](qualification.md). This includes the integrated core tools and adds Bun, Deno, .NET SDK and Zig.
  - The existing pinned Flutter plugin retains its integrated install path.

  Install is disabled, with a reason, for every other backend family:
  - Needs another toolchain or a shared location: `npm`, `pypi`, `cargo`, `go`, `gem`, `conda` and `spm`.
  - Runs unpinned plugin code: `vfox` and `asdf`, except the existing Flutter pin.
  - Downloads from a source that the pin does not guarantee to verify: `aqua`, `github`, `gitlab`, `http` and `packslip`. The pinned Aqua backend installed a release without a published digest during qualification. Its rows are browsable and its new installs stay disabled in v1.

  An entry whose preferred backend is ineligible but which lists an eligible alternative installs through that alternative, and the version view names the backend used. A registry name or a remote release list cannot confirm that a Windows x64 build exists for an individual release. An install failure is classified as one of:
  - no Windows x64 build for this release
  - checksum missing or mismatched
  - network unavailable
  - other

  Ticket 04 records the signal for each class. An unrecognised failure falls into "other" and shows mise's message. A release found to have no Windows build is remembered for the session and marked on its tile. Adding another backend family is a separate decision and is out of this spec.
- **Catalog loading.** Load the registry rows independently of any version list. Fetch versions with `mise ls-remote <backend id>` only when a version view opens, one tool and distribution at a time. The latest-version column reads "Not checked" until this app session has fetched that tool's versions. After that, it shows the newest stable version from the in-memory result, which is not persisted. Opening Catalog runs only `mise registry`. It never installs a plugin or backend, and it never downloads mise by itself. Registry reads need the verified pinned mise already on disk; an older mise's registry does not match the pin. Without that mise, Catalog shows a state naming the one-time download and its size (`MISE_WINDOWS_X64_ZIP_BYTES`), with a Download action that uses the existing download feedback. If the download fails or the machine is offline, Catalog shows an error with Retry. The runner therefore needs a "present only" mode that fails instead of calling `ensure_mise()`.
- **Capability boundary.** Keep the native Windows tool kinds and their current detection, Selection, Effective Installation, Shell Resolution, Use and Tool Profile rules. Model a generic Catalog identity separately from these native kinds. Share the install and uninstall lifecycle for supported Managed Installations. Additional mise tools can be listed, installed and removed even when Whichcraft has no native integration. Show their capability explicitly and omit unsupported Use, switch, profile, external scan and update actions. Git for Windows remains supported by its current discovery and switch flow.
- **Managed tool identity.** Add a domain value `ManagedToolRef`: the exact mise backend identifier (`core:bun`, `aqua:jqlang/jq`) plus an optional distribution (`temurin`, `zulu`). The `ToolManager` port, store layout, inventory readback and `UninstallMethod::Managed` take a `ManagedToolRef` and the exact version token. They no longer take a `ToolKind`. Each integrated `ToolKind` maps to its `ManagedToolRef` in one domain function, which replaces the scattered `mise_tool`, `mise_version`, `display_version` and `mise_installs_dir` matches. Existing installs must resolve to the same directories they use today. `ToolKind` stays the key for detection, Selection, Effective Installation, Shell Resolution, Use and Tool Profiles. Generic tools are always installed by their full backend identifier, never by a registry short name. This keeps their install directory and readback stable when a later registry remaps the short name, and it lets an older mise remove them.
- **Table and return path.** Show display name, description, support, latest known version, installed count or availability, and a Versions or Details action. Search and capability filters compose. Catalog details have an explicit Back to Catalog action that restores the prior search, filter, scroll position and useful focus. Install tool in the header opens Catalog. Selecting a Catalog row opens its version view with that tool resolved.
- **Routing.** Catalog uses `page=catalog`, and its version view adds `tool=<short>`. Both are history entries, so browser Back and Back to Catalog behave the same. Search, filter and scroll are kept in shell memory for the session, not in the URL. The old `install=1` parameter is removed: a link that carries it opens `page=catalog`. The tool-sheet version picker is a dialog over the sheet and adds no history entry. Its success and cancel both close back to the same sheet.
- **Distribution and version identity.** Treat distribution as part of the release identity when the backend exposes alternatives. Preserve the exact backend/version token as well as the display vendor and full version. Do not use a display label or a bare version string to infer the backend. For Java, the distribution is the prefix that `mise ls-remote java` prints. The pinned mise lists `temurin`, `zulu`, `corretto`, `liberica`, `microsoft`, `oracle`, `sapmachine`, `semeru-openj9`, `graalvm` and more, along with JRE, JavaFX, NIK, lite and JCEF variants. A bare version is the `temurin` shorthand (`java.shorthand_vendor`). v1 offers only full-JDK distributions that pass qualification, never the JRE, JavaFX, NIK, lite or JCEF variants. The version token keeps its prefix exactly. Only a bare version gains `temurin-`, which fixes the current rule that would turn `zulu-21…` into `temurin-zulu-21…`. Tool Profile pins map the `IMPLEMENTOR` in a JDK's `release` file to a distribution through one domain table, such as Eclipse Adoptium → `temurin`, Azul Systems → `zulu` and Amazon.com Inc. → `corretto`. An unmapped or ambiguous implementor, such as Oracle Corporation (shared by `oracle` and `openjdk`), stays not installable from a pin, as non-Temurin pins are today. For Python, the pinned mise lists CPython and `pypy` releases. The current Python probe labels every interpreter `Python` (`tools/probes.rs`), so CPython and PyPy installations cannot be told apart today. PyPy is offered only when all four of these hold:
  - It installs on Windows x64 through the pinned mise.
  - The Python probe reports the implementation, CPython or PyPy, as the installation's vendor.
  - The inventory distinguishes the two after a restart.
  - A Tool Profile pin round-trips to the same implementation.

  Otherwise Python gets no distribution control. Saved pins carry vendor `Python`, because the old probe gave every interpreter that label, so such a pin does not say which implementation it meant. Once the probe can tell them apart, a legacy `Python` pin takes its implementation from the pin's own data, never from a version match:
  - If the pin's `preferred_root` still exists, the new probe of that root decides the implementation. The pin then resolves only to that implementation; a CPython pin never resolves to PyPy, and a PyPy pin never resolves to CPython.
  - If the pin has no `preferred_root`, or the root no longer exists, there is no evidence. The pin is shown as not usable, with the reason "saved before Whichcraft told CPython and PyPy apart" and a prompt to save the profile again. It is neither matched by version nor installed.
  - The general `resolve_pin` fallback to the first installation with the same version does not apply to legacy Python pins.
  - The same evidence rule applies wherever a pin is matched to an installation, not only in Apply Profile. That covers `pin_means`, and so `profiles_using` (the Uninstall review's affected profiles and the app query), `repoint_profiles` and missing pins.
  - A legacy pin means an installation only when its version matches and its `preferred_root` is that installation's root. Repointing such a pin also replaces its vendor with the target's implementation.
  - A legacy pin without a root or with a missing root, whose version matches the installation under review, is not counted as using it. It is still listed in the Uninstall review as "may refer to this installation", so the profile does not drop silently out of the review.

  New pins store the implementation (`CPython` or `PyPy`) as the vendor. Preserve Temurin as the familiar Java default and compatibility with prior installations and saved Tool Profile pins. The adapter filters version lists, and validates install tokens, by the ref's distribution, so every picker (Catalog and tool sheet) shares one rule. Today `list_remote` filters only Java, so `pypy…` releases already leak into the Python version list. The Python ref's default distribution is CPython and excludes them, and an install token that does not belong to the ref's distribution is refused before mise runs. PyPy appears only through its own distribution, once ticket 08 enables it. A tool or distribution change invalidates the selected version, size result and outstanding request binding. Preserve existing Flutter plugin pinning. Only show a distribution control for meaningful supported alternatives.
- **Installation confirmation and context.** Reuse the current Install Store confirmation and pinned mise readiness flows. The selected tile and summary show the exact requested tool, distribution, version, destination and any known sizes. Serialize conflicting operations and prevent duplicate submission. Match an existing installation by the resolved identity and store, with a clear installed state and an action to find it. Installing does not apply a Windows Selection. In Catalog, show a result and View installation after readback, leading to the integrated tool sheet or Other tools entry. From an integrated tool sheet, the version picker opens in that context and closes back to the same sheet on success or cancel. A failure remains visible in the picker for retry, and the sheet readback shows the resulting inventory.
- **Pinned engine and isolation.** Continue ADR-0002 for verified mise binaries, data, cache, state and config separate from the user's mise, and pinned Git-backed plugins. Install and remove using the appropriate Install Store with no dependency on the user's personal mise or project configuration. Pass validated arguments directly through the process adapter. Every mise process starts with `<store>\_mise` as its working directory and with `MISE_CEILING_PATHS` set to that same directory. A working directory alone is not enough: the pinned mise still walks up and loads a `mise.toml` in any parent folder of the store. With the ceiling set, `config ls` and `ls` come back empty (verified against the pin on 2026-11-05). The ceiling does not cover the machine-wide system config, which on Windows defaults to `\etc\mise` on the current drive. The runner therefore also sets `MISE_SYSTEM_CONFIG_FILE` to `<store>\_mise\config\system.toml`, a file that Whichcraft never creates. Verified against the pin: a system config file that exists is loaded, and pointing the variable at that missing file loads nothing. Before the isolated values are set, the runner removes every inherited `MISE_*` variable, which includes `MISE_BACKENDS_<TOOL>`, a variable that can override the backend a registry name resolves to. This hardening applies to the existing integrated installs as well, and ticket 03 implements it. The adapter revalidates backend eligibility and exact release input before running a mutation. Do not silently switch the Selection, alter PATH or create shims. Reuse the verified older mise fallback for offline listing and removal where supported by ADR-0002. Fetch the pinned release before operations that require the newer engine, with the existing download feedback.
- **Durable inventory.** Integrated tools keep the existing filesystem scan. Generic Managed Installations are read back with `mise ls --json` in each current and earlier Install Store, through the maintenance runner. A directory name does not identify a backend, so a filesystem scan alone is insufficient. An entry counts as a Managed Installation only when all of these hold:
  - mise reports it with `"installed": true`. `mise ls --json` also lists requested but missing versions with `installed: false`, and their `install_path` already points inside the store (verified against the pin).
  - The install root exists as a directory, both when the list is shown and when an uninstall is applied.
  - Its `install_path`, once fully resolved, lies inside the resolved `<store>\_mise\data\installs\`.
  - No path component from the store root down to the install root is a reparse point. This covers the tool directory and any parent junction, not just the leaf.

  A junction anywhere on that path that points outside the store disqualifies the entry, which is then neither listed nor offered for removal. A folder left by a failed install is not a Managed Installation unless mise reports it as installed. Ticket 04 records how the pin marks an incomplete install. This is the generic Installation Root rule, because these tools have no identifying file like a JDK's `release`. When no verified mise is on disk, Other tools reports that it cannot be read until the pinned mise is downloaded. No new persisted index is added. Use the actual install readback and existing store-aware inventory as authority. Retain the canonical tool/backend, exact installed release, display distribution, Installation Root and owning Install Store as needed to identify each Managed Installation after restart. Account for both the current and earlier Install Stores. Do not import the user's separate mise installations as app-owned. Preserve old integrated installs and profile pins without requiring reinstallation. Show generic entries in Other tools in Developer tools as compact rows per installation. Distinguish entries with the same visible version by their distribution or store/location. Keep the existing Inventory Only SDK sections and integrated installation counts meaningful.
- **Specific uninstall.** Open the existing style of review and confirmation for one exact Managed Installation. Validate ownership, store membership and installation identity at apply time. Refuse a stale, ambiguous or external target. Remove through the pinned backend in the owning Install Store and read back the result. Reuse the uninstall journal and recovery policy for interrupted operations. Preserve sibling versions, other stores, unrelated files, Tool Profiles and Windows environment. Known integrated installations continue using the existing replacement and review rules when applicable. Where an installation or partial cleanup cannot be verified, report it rather than advertising successful removal or deleting a guessed path. The offline fallback to an older verified mise applies only when that mise's `ls --json` in the owning store lists the exact target. Otherwise the uninstall is refused, with a reason that the pinned mise must be downloaded first.
- **Git & SSH navigation.** Combine the current pages in the shell under one Git & SSH entry with two tabs. Use the same repository selection across tabs and keep each executable control explicit. Route existing Git/SSH entry points and links to the corresponding tab, including Configure Git from its tool sheet. The page is `page=git-ssh&tab=git|ssh`, and the old `page=git-config` and `page=ssh` links redirect to the matching tab. Use the existing configuration use cases, supported edits, impact preview, apply, readback, Undo and recovery. Keep drafts, request bindings and tooltips scoped to the relevant tab and Repository Context. Follow ADR-0007 for native Git, static SSH inspection and the separate configuration journal.
- **Header and Settings.** In A, the app header keeps only the language control and the existing update notice. The theme toggle, Source and Licenses leave the header, as in the selected prototype. Theme stays in Settings → Appearance, and Source and Licenses move to Settings → About. Place Open terminal, Rescan and Install tool in the Developer tools page header, preserving current availability and progress behavior. Rename the existing collapsible per-tool section to Quick access. It lists the integrated tools only, and Other tools does not appear there. Catalog sits directly below Developer tools. Retain the Settings destination at the bottom and separate Tool profiles and Environment destinations.
- **Architecture and UI quality.** Follow ADR-0005. Extend the existing Rust application and tool-manager boundaries and the typed app services as required for generic tool descriptors and operations. Use the current MVI and write coordination patterns for user-visible state, stale results and readback invalidation. Reuse the UI library, localization keys and current focus behavior. Localize new production labels in the six existing languages (en, ja, ko, ru, vi, zh-CN). Navigation, tab, Catalog, Other tools and About labels go in the main locale files, including the Git & SSH entry and its tab names. The body of the Git/SSH workspaces stays in the English-only `configuration.en.json` namespace, and translating it is out of scope. Keep version filters in the normal UI typeface and full version identifiers legible. Provide accessible table headers, selected states, labeled controls, keyboard tab navigation, and visible progress and failure feedback in both themes. Check the shell at 900×600 and a larger desktop window.

## Testing Decisions

- **Primary UI seam.** Exercise the real Desktop Shell through its injected `AppServices` and existing write coordinator, using the current fake Tools, Platform and Configuration services. Prefer interaction through named controls and assertions on visible results and the effects at this boundary. Reuse the desktop shell install, tool sheet, switch, uninstall, settings and configuration workspace test patterns. Avoid assertions on hook state, CSS classes or the internal command sequence unless part of the contract being verified.
- **Catalog and context checks.** Cover menu and header navigation, table columns and filters, result states, tool and distribution request races, exact version selection, duplicates, confirmation and retry, first Install Store confirmation, and return to the same scroll/filter context. Exercise both Catalog installation and tool-sheet installation with success, cancel and failure. Verify that the right installation appears after readback, that Use is still explicit, and that Other tools omits unsupported actions.
- **Application seam.** Verify install/list/uninstall behavior through the Rust application service using existing fake host, store and tool-manager ports. Reuse the application tests that prove store ownership, multiple stores, inventory refresh and uninstall journaling. Assert externally visible outcomes for new and prior installations, two versions with a shared display label, duplicates, a failed install, a stale uninstall target, an interrupted removal and offline removal. Verify that environment and unrelated installations are unaffected.
- **Pinned backend qualification.** Use the existing mise runner fake for adapter contract cases that cannot be demonstrated at the application seam. Run a scoped Windows integration contract with an isolated Install Store for each backend family enabled by the release. Verify actual version resolution, owned root readback, install and exact removal, offline fallback where applicable, and environment isolation. Prior art includes the Node, Temurin/Python/Go, Flutter and multi-store mise contracts. Treat sample data in the prototype as presentation evidence.
- **Shell regression checks.** Verify shared repository context across Git config and SSH while keeping the separate executable/client and draft behavior. Reuse the current Git/SSH edit, preview, Apply and Undo regressions. Exercise the Settings About links and existing Licenses dialog, translated labels, keyboard focus, and the selected layout in dark and light at the supported minimum size. Cover the adopted layouts and flows rather than screenshot-testing the discarded variants.

## Out of Scope

- Managing arbitrary custom backend URLs, user-installed mise plugins or the user's personal mise configuration from Catalog.
- Promising installation for every registry entry regardless of Windows compatibility, isolation, plugin pin or ownership guarantees.
- Native Windows switching, Shell Resolution support, external detection, automatic updates or Tool Profiles for arbitrary Catalog tools.
- Per-project versions, mise activation or shims, changes to the Windows Selection policy, and a different multi-user Install Store model.
- Installing Git for Windows through mise or expanding the existing Git/SSH editing surface, SSH evaluation rules or configuration journal behavior.
- Enabling any backend family outside the v1 eligibility list, and translating the `configuration.en.json` workspace bodies.
- Replacing the original integrated tool cards, revising Environment or Tool Profiles, introducing a separate Installed tab in Catalog, or shipping prototype variants, controls, mock services or fixture versions.

## Further Notes

- The design reference is branch `codex/mise-tools-prototype`, commit `9c0decc`. Run `npm run prototype:mise-tools` in that worktree and open `page=install&nav=A&catalog=B&versions=C`. Add `catalogTool=java` to inspect the selected version picker directly. The prototype includes simulated installations and read-only configuration examples. Production behavior comes from the existing application services.
- The existing installation tests cover a fixed `ToolKind` set and a Temurin-specific Java mapping. Extending the registry, provider identity and ownership model is substantive backend work. The catalog is ready for implementation with the eligibility criteria above. Its actual available tools and versions are determined by the pinned release and the Windows qualification results.
- Keep user-facing installation and navigation documentation aligned with the shipped behavior, including which tools can be switched and where generic Managed Installations are listed.
- Facts checked against the pinned mise `2026.10.17` on 2026-11-05, with an isolated data dir:
  - `registry --json` returns 1,064 rows, including alias rows. With `--hide-aliased` it returns 1,013, keeping for example `1password`, `7zip` and `ripgrep` and dropping their alias rows. Both have the fields listed under Catalog source. It has no version or operating-system data.
  - Counted by first backend, there are 695 `aqua`, 190 `github`, 43 `vfox`, 42 `npm`, 24 `pypi`, 14 `core` and a few others. Counted by any listed backend, 712 rows have `aqua`.
  - `registry --json --security <name>` reports checksum and attestation features per tool, but resolving the security features of every row is slow.
  - `ls-remote` reports no sizes, so most generic tools will show unknown sizes.
- Implementation tickets are in `issues/`:
  - 01 Git & SSH entry
  - 02 Header, Settings → About and Developer tools header
  - 03 `ManagedToolRef` refactor
  - 04 Pinned backend qualification
  - 05 Catalog browse
  - 06 Install from Catalog
  - 07 Other tools inventory and uninstall
  - 08 Java and Python distributions
  - 09 Tool-sheet install in context

  01, 02 and 03 can start in parallel. Ticket 04 can start alongside them only through a runner that meets the same isolation rules as 03 (working directory, ceiling, system config and `MISE_*` scrub). Otherwise it waits for 03.

## Comments

- 2026-11-05: Spec review. Settled backend eligibility, `ManagedToolRef` identity, generic Installation Root, the Java token and pin mapping, routing, header/theme, localization scope and offline uninstall limits against the code and the pinned mise. Split into nine tickets.
- 2026-11-05: Second review (6 findings), all confirmed against the code and accepted:
  - The mise process now has an isolated working directory and a scrubbed `MISE_*` environment.
  - The UI never claims a Windows build for aqua before install, and checksum gating is required.
  - The generic root rule now checks the full resolved path, including parent junctions.
  - PyPy needs an implementation-aware probe before it can be offered.
  - Catalog never downloads mise by itself.
  - Ticket 05 now depends on 02 and 07.
- 2026-11-05: Third review (1 P1, 2 P2), confirmed with the pinned mise and accepted:
  - A working directory in the store did not stop a parent `mise.toml` from loading, so `MISE_CEILING_PATHS` is now required.
  - Inventory now requires `installed: true` and an existing root, because `mise ls --json` lists missing versions with paths inside the store.
  - Legacy `Python` vendor pins now resolve by probe evidence and never quietly pick PyPy.
- 2026-11-05: Fourth review (1 P1, 2 P2), confirmed against the pin and the code, and accepted:
  - `MISE_SYSTEM_CONFIG_FILE` now points at a file inside the store that never exists, which closes off the system config.
  - A legacy Python pin now takes its implementation only from `preferred_root` evidence, and a pin without evidence is not usable.
  - Distribution filtering moved into the adapter, which also fixes PyPy leaking into today's Python version list.
- 2026-11-05: Fifth review (2 P2/P3), confirmed against the code and accepted:
  - The legacy Python pin evidence rule now also covers `pin_means`, `profiles_using`, `repoint_profiles` and the Uninstall review.
  - Ticket 09 now depends on 01.
  - Ticket 04 starts only with an isolated runner.
- 2026-11-05: Windows qualification confirmed four additional core tools and nine full JDK distributions. Aqua remains disabled for new installs because the pinned engine accepted `dust@0.8.6` without a published checksum. The old pinned engine can list and remove exact core and Aqua releases. See [qualification](qualification.md).
- 2026-11-20: Completed the final Windows UI pass in the Tauri debug app with live services at 900×600 and 1200×760 in light and dark. The four remaining tickets (01, 02, 05, and 09) are resolved. Other tools showed its empty state on the test machine. Installation and removal coverage comes from the automated suites and the Windows qualification above. Frontend unit tests passed (633), TypeScript passed, and the Windows host Rust library suite passed (355 passed, 24 ignored).
