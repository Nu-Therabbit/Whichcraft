# Windows acceptance continuation — 22 December 2026

Status: partial acceptance; no write or data-loss failure found, one UI bug and several presentation gaps recorded. Retain legacy fallback.

Source: `main` at `c9fd7ba`, Windows 11 Pro 10.0.26300, one local account, not elevated. This run supersedes only the cases listed here; the [24 October matrix](../2026-10-24/RESULT.md), [25 October](../2026-10-25/RESULT.md) and [26 October](../2026-10-26/RESULT.md) reports stay authoritative for the rest. Registry exports, app data, logs and scripts are ignored by the adjacent `.gitignore`.

## Candidate and method

- `npm run tauri -- build` produced both packages. MSI SHA256 `9FF1D4E01503EA86AD98E209B34DE9F300D5F1A062B159FD1646ED5B0E6A7619`; NSIS `616CD22AB7D5E382C007809D2B10AFE1B1D8BB3BED6C598168929D6E054D9882`. The embedded frontend check passed.
- **The installers were not run.** This machine now has a real MSI installation in `C:\Program Files\Whichcraft`, which an install or uninstall could disturb. The GUI under test is `whichcraft.exe` unpacked from the NSIS payload (SHA256 `A102AB3984D19440C0003218E307267E78CAC5337DBADA1412D8A0A07B4EA821`).
- The GUI was driven through a loopback WebView2 debugging port. Clicks went through the page, not native input, so this is not evidence for native keyboard or focus behaviour.
- Install folder and scan roots pointed at owned folders under `C:\WhichcraftAcceptance`. Python was used for switch cases because it is the only tool here that switches in User PATH alone, without UAC.

## Opt-in contracts

| Group | Result |
| --- | --- |
| Registry, process interruption, failure rollback, partial Undo, concurrent writer, new process and new Terminal, shell check, MSI lookup, Recycle Bin, SDK inventory | 9 passed |
| Real downloads: Node, Temurin/Python/Go, two stores, old and new mise, Flutter install and uninstall, Flutter plugin pin, catalog core, Java distribution, PyPy | 9 passed |
| `contract_discovers_the_survey_machine_tools` | FAILED: expects 4 Temurin JDKs; three are installed now and all three were found |
| `contract_path_cleanup_on_this_machine` | FAILED: expects no missing entry containing `%`; `%USERPROFILE%\.dotnet\tools` really does not exist, so reporting it is correct |
| `contract_system_apply_through_uac…`, `contract_cancelled_uac…`, `contract_catalog_aqua_release`, `list_and_select_real_accounts` | NOT RUN (the first two need a person at the UAC prompt) |

Both failures are assertions about the October state of this machine, not product failures.

## GUI cases

| Case | Result | Evidence |
| --- | --- | --- |
| I-10 | PASS | With the mise folder set aside, the app announced mise 2026.10.17, 77 MB, downloaded it, and the file is byte-identical to the previous copy. |
| I-12 | PASS | With the process proxy pointing at a closed port, the download failed with a message and Retry, left no folder behind, and inventory, tool sheets and the switch plan still worked. The switch was planned, not applied, while offline. |
| I-11 | NOT RUN | Wrong checksum was not forced in the GUI. |
| I-8 | PARTIAL | The app has no cancel button. Killing mise removed the version folder and offered Retry; a partial download stayed in the store cache. Killing the app and mise left an incomplete folder that was not listed, and reinstalling completed. Environment unchanged each time. A real network drop was not simulated. |
| I-9 | PARTIAL | Python shows "Download size is not known before installing". |
| P-1 | PASS (Python) | 3.13.16 → 3.13.18: update found, installed beside, switched, and the old version offered for removal and removed. The exact Temurin fixture was not used. |
| E-4 | PARTIAL | Check in shell matched the managed Python after the switch. |
| S-1, S-2 | PASS (Python) | After changing the folder and restarting, both stores were listed. Uninstalling from the old store left the new one working. |
| R-1 | PASS | Managed copies were removed through their own store. |
| R-2 | PARTIAL | Preview for a real Temurin MSI shows `msiexec.exe /x {product code}`. Not executed. |
| R-3, R-4, R-8 | NOT RUN | R-8: a junction under a scan root is not listed, so the refusal could not be reached that way. |
| R-5 | PARTIAL | A fixture uninstaller that leaves the folder is reported with the path and Open folder. The plain-folder follow-up the criterion asks for is not offered. |
| R-6 | PASS (fixture) | A folder-only JDK with a read-only file in `.git` went to the Recycle Bin. |
| R-7 | PASS (scan root, nested tool) | Both refused with a reason and Open folder. Drive root not tried. |
| R-9 | PASS (fixture) | No UninstallString: refused as managed by another tool. |
| R-12 | PASS | Uninstall stayed disabled until a replacement was chosen; the switch was applied first, then the version was removed. |
| R-13 | PASS (fixture) | An uninstaller returning 1602 after the switch: reported as cancelled, the switch stayed and the folder remained. |
| F-1 | PASS (Python and Flutter) | Applying a Python-only profile after a Python + Flutter profile left Flutter unchanged. |
| F-3 | PASS | "Install the unavailable ones, then apply" installed 3.13.17, showed the plan and applied it. |
| F-5 | PASS | Uninstall named the profile and repointed it to the replacement. |
| C-1 | PASS | Four repeats and two missing folders were proposed. Apply removed them; Undo restored HKCU byte for byte. |

## Findings

1. **Bug, stale banner:** after an uninstall switches to a replacement, the tool sheet keeps the banner of the earlier switch. It read "Applied, but new processes don't get Python 3.13.18 yet" after 3.13.18 had been removed and 3.13.17 was in effect.
2. **Unhelpful install error:** when mise dies, the only message is "mise by @jdx – installing 1 tool".
3. **Orphaned install:** closing the app during an install leaves `mise.exe` running, and it finishes the install in the background.
4. **Wrong error category:** the failed mise download is shown as "Invalid input: download mise: …".
5. **R-5 gap:** see the table.

## Fixes checked the same day (uncommitted)

An unpackaged release build with the fixes (SHA256 `6EF0184B71DED2A1962FEDDAC7F704F938456120FC2E69A326360AE22D1D6B55`) replaced the executable for these checks. The offline case ran on the build before it, whose download code is the same.

| Finding | Observed |
| --- | --- |
| 1 Stale banner | After uninstalling the switched-to version with a replacement, the banner is gone. |
| 2 Install error | Killing only mise shows "mise stopped before the install finished and reported no error (exit code 1)" with Retry. |
| 3 Orphaned install | Force-closing the app during a Node install ended mise too. The cut-off folder (2,408 entries, `node.exe` present) is not listed, but stays on disk until that version is installed again, so I-8 stays PARTIAL. |
| 4 Error category | Offline: "Could not download mise: error sending request…" with Retry. |
| 5 R-5 | A leftover folder is offered for the Recycle Bin when all plain-folder conditions hold. While a program had it open, or its uninstall entry still existed, the move was refused with the reason; after the program closed, the same button moved it. |

A leftover that has lost the files identifying the tool, such as `java.exe`, is refused, because the plain-folder conditions require them. Moving one out of `C:\Program Files` without elevation was not tested.

Fixed after these checks, covered by unit tests and not yet run in a packaged build: in the legacy tools panel, changing tool while the app read back after an incomplete uninstall left Uninstall disabled, and a failed readback hid the uninstall result.

## Restoration

- HKCU and HKLM Environment exports are byte-identical to the exports taken before the run. HKCU SHA256 `B0C77366DABF7806C124431FF0BBFD8C9ECDAB47968AC7697C13050B1B9629BD`; HKLM `2D31E297553761DEC0004DF9221F0B7BE858BF92E5D81C9D806B692E7B0B3A4B`. Before restoration the only difference was that switching had moved the Python entry to the front of User PATH.
- Settings, selection, journal and snapshots match their backups by hash. This run's journal records were copied here and removed, so Undo does not refer to test changes. The original mise folder is back.
- Test stores, fixtures and the owned uninstall keys were removed. Two harmless test folders remain in the Recycle Bin. Older folders under `C:\WhichcraftAcceptance` were left alone.

## Remaining gates

- **Needs a person:** UAC consent and cancellation on this build, and A-4 and A-6 in the GUI itself.
- **Needs another machine or account:** clean install and upgrade, another administrator's credentials, PowerShell 7, cmd AutoRun.
- **Still runnable here:** I-11, T-3, R-3, R-4, R-8, exact Temurin and Node fixtures, a real external MSI/Inno removal, and installer runs once the real installation may be touched.

The user closed tickets 19 and 20 later the same day with these gates still open. Ticket 18 stays open, and 21 must not remove legacy until the user accepts the open cases or they pass.
