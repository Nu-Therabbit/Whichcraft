# Qualify the pinned mise backends on Windows

Status: resolved
Type: research
Spec: [Developer Tool Catalog and Managed Installations](../spec.md) — Backend eligibility, Durable inventory, Distribution and version identity
Start condition: run every probe through ticket 03's runner, or through a runner that meets the same isolation rules (working directory, `MISE_CEILING_PATHS`, `MISE_SYSTEM_CONFIG_FILE` and the `MISE_*` scrub). If neither exists yet, wait for 03.

## Question

What exactly does the pinned mise (`MISE_VERSION`) do on Windows x64 for the backends and distributions this spec enables? Record the answers in `.scratch/mise-tool-catalog/qualification.md`. Tickets 05–08 depend on them.

Run every probe the way production will run it, never against the user's mise or the app's real store:
- Use the isolated `mise_env` layout (see `src-tauri/src/whichcraft/mise/manager.rs`) pointed at a temporary store.
- Start with a working directory inside that store. Set `MISE_CEILING_PATHS` to that same directory, and set `MISE_SYSTEM_CONFIG_FILE` to a file inside the store that does not exist.
- Put the temporary store inside a parent folder that holds its own `mise.toml`. Also point an inherited `MISE_SYSTEM_CONFIG_FILE` at a config file that adds a tool. Before recording any answer, record `mise config ls` to show that neither the parent config nor that system config is loaded.
- Remove every inherited `MISE_*` variable first, using the same scrubbed runner as ticket 03 or an equivalent. Before recording any answer, record the effective settings, for example with `mise settings ls` and `mise doctor` run inside the probe environment, to show that no user override reached it.

## Answers needed

1. **Core allowlist.** Which `core:` registry tools besides java, node, python and go install into the store with a readable `install_path` and remove cleanly? Candidates include bun and deno; list every `core:` row. The result is the allowlist constant for ticket 05.
2. **Aqua on Windows.** Run `ls-remote`, `install` and `uninstall` for each of these cases, recording the output and exit codes:
   - `aqua:jqlang/jq`
   - an aqua package that has no Windows asset
   - an aqua release whose recipe has no checksum
   - a forced network failure

   From those runs, answer:
   - Does `ls-remote` list releases that have no Windows asset? The spec assumes it does.
   - What signal separates each install-failure class in the spec: no Windows build, checksum missing or mismatched, network, and other? The classes are matched against mise's stderr, so record the exact text and whether it is stable.
   - Is checksum verification on by default, and which setting turns it off?
   - Does the pinned mise refuse a release that has no checksum, or install it unverified? If it installs it unverified, the verdict is "aqua stays disabled".
   - Does `registry --json --security <short>` reliably predict a checksum for a given release?
3. **Readback shape.** What does `mise ls --json` (with no tool argument) print for tools installed by full backend identifier? What install directory names result, and does mise create junctions or symlinks inside `installs\`, for example alias links like `latest`? After an install is interrupted or fails, what is left on disk, and what do `installed` and any incomplete marker say about it? Does the generic Installation Root rule in the spec hold?
4. **Older mise.** Using the previous pin from the app-update contract test, can it `ls --json` and `uninstall` a core and an aqua tool that the current pin installed?
5. **Java distributions.** Which full-JDK prefixes from `ls-remote java` install on Windows x64? Record the `IMPLEMENTOR` value in each `release` file, and which implementors are ambiguous. The result is the distribution list and mapping table for ticket 08.
6. **PyPy.** Does a `pypy` release install on Windows x64? Which files in its root, or which `--version` output, identify it as PyPy rather than CPython? The answer is what the probe in ticket 08 needs. If PyPy does not install, the verdict is that Python gets no distribution control, and ticket 08 skips Python.
7. **Sizes.** Can any enabled backend report a download size before installing?

## Acceptance

- `qualification.md` answers 1–7 with the commands run, the trimmed output and a verdict for each.
- Add ignored Windows contract tests next to the existing ones in `src-tauri/src/whichcraft/adapters/contract/mod.rs`, for a core generic tool, an aqua tool and one non-Temurin JDK. Each covers isolated install, owned-root readback, exact uninstall and environment isolation.
- The spec is updated wherever an answer contradicts it, with a dated comment.

## Comments

- 2026-11-20: `qualification.md` exists with sections for questions 1–7, and the ignored contract tests (core bun, aqua jq, zulu JDK, PyPy) are in `adapters/contract/mod.rs`. Still open: question 3 does not say whether mise creates junctions or alias links inside `installs\`, what an interrupted install leaves on disk, or whether the Installation Root rule holds. The answers also have no explicit verdict line each.
- 2026-11-20: Question 3 is now answered with a probe of alias links and an interrupted install, and `qualification.md` ends with one verdict per question. All acceptance items are met; the Windows contract tests stay `#[ignore]`d.
