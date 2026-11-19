# Pinned mise qualification on Windows x64

Run on 2026-11-05 with the pinned `v2026.10.17` Windows x64 archive and executable, both checked against the hashes in `pins.rs`. The earlier engine for the compatibility test was `v2026.9.18`, verified with the archive hash from the existing app-update contract.

## Runner preflight

Each invocation used a temporary Install Store and started in its `_mise` directory. The runner removed inherited `MISE_*` values before setting data, cache, state, config, global config, a missing `system.toml` and `MISE_CEILING_PATHS` to the store-owned paths. The parent and inherited system config both declared `node = "1.2.3"`. The parent environment also declared `MISE_BACKENDS_NODE=poison-node` and `MISE_JOBS=1`.

| Command | Result |
| --- | --- |
| `mise config ls` | Exit 0, empty stdout. Neither fixture loaded. |
| `mise settings ls` | Exit 0, no inherited jobs override. |
| `mise registry --json --hide-aliased` | Exit 0, 1,013 rows. |

## Core backends

The registry returns 13 canonical `core:` rows on Windows. Java, Node.js, Python and Go retain their integrated paths. Use these four additional tools in the v1 allowlist.

| Backend | Exact install token | Install, `ls --json`, exact uninstall |
| --- | --- | --- |
| `core:bun` | `1.4.4` | All exit 0, owned directory `installs/bun/1.4.4`. |
| `core:deno` | `2.9.8` | All exit 0, owned directory `installs/deno/2.9.8`. |
| `core:dotnet` | `10.0.403` | All exit 0, owned directory `installs/dotnet/10.0.403`. |
| `core:zig` | `0.17.1` | All exit 0, owned directory `installs/zig/0.17.1`. |

For each, run `mise ls-remote --json <backend>`, `mise install -- <backend>@<token>`, `mise ls --json`, then `mise uninstall -- <backend>@<token>` and read back again. `core:elixir`, `core:erlang`, `core:ruby`, `core:rust` and `core:swift` returned release lists. They remain disabled because an isolated install and removal were not qualified for those toolchains. In particular, a tool that delegates to another toolchain or host package installer needs its own ownership checks.

## Aqua

| Case | `ls-remote --json` | `install -- <id>@<token>` | Exact uninstall |
| --- | --- | --- | --- |
| `aqua:jqlang/jq@1.8.2` | 0, lists `1.8.2` | 0, `jq-windows-amd64.exe` | 0 |
| `aqua:asciinema/asciinema@3.2.1` | 0, lists `3.2.1` | 1, `unsupported env: windows/amd64` | No installed target |
| `aqua:bootandy/dust@0.8.6` | The pinned resolver accepts the exact release | 0, verbose output reports `generate checksum` | 0 |
| jq with HTTP and HTTPS proxies pointed to loopback port 1 | The network failure was injected on install in a fresh store | 1, `error sending request` and Windows socket error 10061 | No installed target |

`mise registry --json --security jq` reports a recipe checksum and GitHub attestations. `mise registry --json --security dust` reports neither. The GitHub release response for dust 0.8.6 has `digest: null` for the Windows asset. The engine generated a checksum from downloaded bytes and still returned success. A generated hash can detect later changes to those bytes, while a published checksum supplies an independent expected value. **Aqua stays disabled in Catalog for this release.** A registry feature describes recipe metadata, so its presence alone cannot prove that a particular release has a published checksum. Aqua checks recipe checksums when available and has separate switches for provenance such as `MISE_AQUA_GITHUB_ATTESTATIONS`, `MISE_AQUA_COSIGN` and `MISE_AQUA_MINISIGN`. The default runner did not enforce the presence of an upstream checksum.

The adapter classifies the observed unsupported-platform and network signals. A checksum missing or mismatched message is a separate class. Other errors retain mise's message. A long temporary path produced Windows error 3 while mise wrote a partial-download sidecar. The same releases succeeded under a shorter path, so this error belongs to Other and does not establish Windows incompatibility.

## Readback and earlier engine

`mise ls --json` with no tool argument groups exact installed releases by backend key. Core tools use their canonical short key such as `bun`, while jq uses `aqua:jqlang/jq`. Typical installed rows look like `{ "version": "1.4.4", "install_path": "<store>\\_mise\\data\\installs\\bun\\1.4.4", "installed": true, "active": false }`. `ls --json <backend>` returns an array of rows. The failed Aqua and download-path probes did not report an installed row. Requested missing versions and broken alias entries can report an in-store path with `installed: false`.

The current pin installed both Bun and jq in one isolated store. The verified `2026.9.18` binary then passed `config ls`, listed both exact installs with `ls --json` and removed both with the full backend ID and exact token. All five commands returned 0. Its final list contained only broken version aliases with `installed: false`. Whichcraft discards those and rejects reparse points at any level of an owned root. The SHA-256 of the extracted, qualified older executable is `18a35dddfc8be4af44ff983333eee94fa482e53586536dcf625f0d66fedf0026`.

## Java distributions

`mise ls-remote --json java` returned the exact tokens below. Each sample installed into the owned Java directory, supplied `release` metadata and removed by the same token. Other distribution prefixes remain outside the v1 allowlist pending qualification.

| Token | `IMPLEMENTOR` |
| --- | --- |
| `temurin-21.0.13+9.0.LTS` | Eclipse Adoptium |
| `zulu-21.54.109.0` | Azul Systems, Inc. |
| `corretto-21.0.13.0.11` | Amazon.com Inc. |
| `liberica-21.0.13.0.3+5` | BellSoft |
| `microsoft-21.0.13.0.2` | Microsoft |
| `sapmachine-21.0.13.0.3` | SAP SE |
| `semeru-openj9-21.0.13.0` | IBM Corporation |
| `oracle-21.0.12.1` | Oracle Corporation |
| `openjdk-21.0.2` | Oracle Corporation |

Oracle and OpenJDK remain ambiguous for install-from-pin. Zulu reported `JAVA_VERSION="21.0.13.0.3"` for release token `zulu-21.54.109.0`. Whichcraft uses the exact token from a remembered managed root to reinstall that release, and treats an external pin without a matching release as unavailable.

## Python distributions and sizes

`mise ls-remote --json python` listed `pypy3.12-8.0.1`. `mise install -- python@pypy3.12-8.0.1`, readback and exact uninstall all returned 0. `python.exe --version` reported `Python 3.12.15` on the first line and `PyPy 8.0.1` on the build line. The probe uses both to recover `pypy3.12-8.0.1`; CPython retains its Python version number. A Windows contract exercises native probe, managed inventory and saved pin readback.

`ls-remote --json` reported release tokens and optional creation times with no download or installed sizes. Keep the existing provider-specific size lookups for integrated tools where supported. Additional releases display unknown sizes.

## Alias links and interrupted installs

Added 2026-11-20 with the same pinned `v2026.10.17`, in a temporary store that used the isolated runner environment (data, cache, state, config, missing `system.toml` and `MISE_CEILING_PATHS` all inside the store, inherited `MISE_*` removed). The store was deleted afterwards.

- **Alias links.** After `install core:bun@1.4.3` and `install core:bun@1.4.4`, `installs\bun` held the two real directories plus three reparse points: `1`, `1.4` and `latest`. Each is a link that the Windows file attributes report as a reparse point. `mise ls --json` returned only the two exact versions, both `installed: true`, and listed none of the aliases. Two bookkeeping files also appear, `installs\.mise-installs.toml` and `installs\bun\.mise.backend.toml`. They are files, so they are never install roots.
- **Interrupted install.** `install core:deno@latest` was killed 1.5 seconds in. It left `installs\deno\2.9.8`, a directory with no `bin`, and the `deno` tool directory. `mise ls --json` listed no `deno` entry at all, so the leftover has no row, and Whichcraft's inventory, which is built only from `ls --json` rows, never shows it. The other install in the store was unaffected.
- **Installation Root rule.** It holds. A root must be an exact `installed: true` row, inside `installs`, with no reparse point from the store down to the root. The alias links fail the third test, and the partial folder fails the first.

## Verdicts

| Question | Verdict |
| --- | --- |
| 1 Core allowlist | `bun`, `deno`, `dotnet`, `zig` enabled. `elixir`, `erlang`, `ruby`, `rust`, `swift` disabled. |
| 2 Aqua | Stays disabled: a release without a published checksum installs with a generated one, and `registry --security` cannot predict a published checksum. |
| 3 Readback shape | `ls --json` groups exact installed rows by backend key. Alias reparse points exist and are never listed. A partial install leaves a folder with no row. The Installation Root rule holds. |
| 4 Older mise | The `2026.9.18` binary lists and removes both the core and the Aqua install. |
| 5 Java | Nine full-JDK prefixes install. Oracle and OpenJDK are ambiguous for install-from-pin. |
| 6 PyPy | Installs. `python.exe --version` identifies it, so Python gets a distribution control. |
| 7 Sizes | No enabled backend reports a size before install. |
