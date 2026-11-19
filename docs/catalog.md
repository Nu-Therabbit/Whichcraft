# Catalog and managed installations

Open **Catalog** in the sidebar, or click **Install tool** next to the search box in **Developer tools**. If Whichcraft's pinned mise engine is missing, use **Download** to fetch it. Whichcraft verifies the executable and runs it with separate data and configuration directories in the chosen Install Store.

## Browse tools

| View | What it shows |
| --- | --- |
| **Installable** | Tools Whichcraft can install with the pinned engine on Windows. This is the default view. |
| **Installed** | Catalog tools for which Whichcraft detected an installation. |
| **All tools** | The pinned mise registry, including entries whose availability explains why Whichcraft cannot install them. |

Search matches tool names, aliases, and descriptions. **Backend** filters by backend family, such as `core` or `aqua`, as listed in the mise registry. **Ecosystem** and **Type** use Whichcraft's curated labels, which currently cover 47 tools. To find tools without labels, clear the Ecosystem and Type filters and use search or the Backend filter in **All tools**. Search, filters, and the current results page are retained when you return from a tool's release view.

Catalog gets names and backends from `mise registry --json --hide-aliased`. The **Latest version** column can use the public [mise-versions index](https://github.com/jdx/mise-versions/blob/main/docs/versions-index.md) before you open a tool. That summary can differ from the releases for a particular backend, distribution, or Windows build. **Versions** loads the release list through the pinned engine for the chosen tool and distribution. If the index is unavailable, the Catalog still opens and per-tool version lookups remain available.

## Install and manage versions

| Tool group | Supported in Whichcraft |
| --- | --- |
| **Java, Node.js, Python, Go, Flutter** | Install through Catalog or **Install another version** in the tool's sheet. Use **Use** in Developer tools to review and apply a Windows Selection, or include an installation in a Tool Profile. |
| **Bun, Deno, .NET SDK, Zig** | Install from Catalog and review removal under **Developer tools → Other tools**. These installations have no Whichcraft Windows Selection or Tool Profile entry. |
| **Git** | Switch between existing installations from Developer tools. |

Java offers several JDK distributions, including Temurin, Zulu, and Corretto. Python offers CPython and PyPy. Pick the distribution and exact release, review the Install Store and size when available, then confirm. Installation adds the version to inventory. **Use** is the separate step that changes which integrated installation Windows uses by default.

## Network requests

Whichcraft checks for app releases on GitHub and reads the public version index when browsing Catalog. The pinned mise engine contacts tool sources for release metadata and downloads. Its default reporting can send successful install statistics to mise-versions. See [mise's versions-host tracking setting](https://mise.jdx.dev/configuration/settings.html#use_versions_host_track).
