import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { AppServicesProvider } from "../../composition/AppServicesContext";
import { splitWhichcraftApi } from "../../composition/appServices";
import { configureProductionServices } from "../../composition/createProductionServices";
import { UndoProvider } from "../../contexts/UndoContext";
import type { WhichcraftApi } from "../../contracts";
import { WriteCoordinatorProvider } from "../../coordination/WriteCoordinatorContext";
import { fakeApi, inst } from "../../test/toolsTestHarness";
import type { CopyVersion, KnownTool, ManagedBy, VersionNotReadReason } from "../tools/types";
import { DesktopShellApp } from "./DesktopShellApp";

const rust: KnownTool = {
  id: "rust",
  name: "Rust",
  commands: ["rustc", "cargo", "rustup"],
  effective: { path: "C:\\cargo\\rustc.exe", directory: "C:\\cargo", target: "C:\\cargo\\rustup.exe" },
  shadowed: [],
};
const gh: KnownTool = {
  id: "gh",
  name: "GitHub CLI",
  commands: ["gh"],
  effective: { path: "C:\\all\\gh.exe", directory: "C:\\all", target: null },
  shadowed: [{ path: "C:\\mine\\gh.exe", directory: "C:\\mine", target: null }],
};

function show(overrides: Partial<WhichcraftApi>) {
  configureProductionServices(
    splitWhichcraftApi(
      fakeApi({
        listToolInstallations: async (tool) =>
          tool === "node" ? [inst("node", "22.0.0", "C:\\node", { effective: true, selected: true })] : [],
        ...overrides,
      }),
    ),
  );
  render(
    <UndoProvider>
      <AppServicesProvider>
        <WriteCoordinatorProvider>
          <DesktopShellApp />
        </WriteCoordinatorProvider>
      </AppServicesProvider>
    </UndoProvider>,
  );
}

const section = () => screen.findByRole("region", { name: "Also on this computer" });

describe("known tools on the Developer tools page", () => {
  beforeEach(() => configureProductionServices(null));
  afterEach(() => vi.unstubAllGlobals());

  it("lists each tool with the file that runs, where a link leads and the hidden copies", async () => {
    show({ getKnownTools: async () => [rust, gh] });
    const region = await section();
    const row = async (name: string) => (await within(region).findByText(name)).closest("li") as HTMLElement;
    expect(await row("Rust")).toHaveTextContent("C:\\cargo\\rustc.exe");
    expect(await row("Rust")).toHaveTextContent("C:\\cargo\\rustup.exe");
    expect(await row("GitHub CLI")).toHaveTextContent(/Shadowed.*C:\\mine\\gh\.exe/);
    expect(region).toHaveTextContent(/PATH/);
  });

  it("offers only opening the folder and copying the path", async () => {
    const openFolder = vi.fn(async () => {});
    show({ getKnownTools: async () => [rust], openFolder });
    const region = await section();
    const user = userEvent.setup();
    await user.click(await within(region).findByRole("button", { name: "Open folder: Rust" }));
    expect(openFolder).toHaveBeenCalledWith("C:\\cargo");
    await user.click(within(region).getByRole("button", { name: "Copy path: Rust" }));
    expect(await navigator.clipboard.readText()).toBe("C:\\cargo\\rustc.exe");
    expect(await within(region).findByRole("status")).toHaveTextContent("Path copied");
    expect(within(region).getAllByRole("button")).toHaveLength(2);
  });

  it("says why a folder could not be opened", async () => {
    show({
      getKnownTools: async () => [rust],
      openFolder: async () => {
        throw new Error("folder is gone");
      },
    });
    const region = await section();
    await userEvent.click(await within(region).findByRole("button", { name: "Open folder: Rust" }));
    expect(await within(region).findByRole("alert")).toHaveTextContent("folder is gone");
  });

  it("is searched by tool and command name together with the cards", async () => {
    show({ getKnownTools: async () => [rust, gh] });
    await within(await section()).findByText("Rust");
    const search = screen.getByRole("searchbox", { name: /search tools/i });
    await userEvent.type(search, "cargo");
    expect(within(await section()).getByText("Rust")).toBeInTheDocument();
    expect(screen.queryByText("GitHub CLI")).not.toBeInTheDocument();
    expect(screen.queryByText("No tools match your search.")).not.toBeInTheDocument();

    await userEvent.clear(search);
    await userEvent.type(search, "zzz");
    expect(screen.getByText("No tools match your search.")).toBeInTheDocument();
    expect(screen.queryByRole("region", { name: "Also on this computer" })).not.toBeInTheDocument();
  });

  it.each([
    ["is still loading", () => new Promise<KnownTool[]>(() => {}), "Loading…"],
    ["failed", async () => { throw new Error("registry is locked"); }, /registry is locked/],
  ])("does not claim a search found nothing while the list %s", async (_, getKnownTools, shown) => {
    show({ getKnownTools });
    await within(await section()).findByText(shown);
    await userEvent.type(screen.getByRole("searchbox", { name: /search tools/i }), "cargo");
    expect(screen.queryByText("No tools match your search.")).not.toBeInTheDocument();
    expect(within(await section()).getByText(shown)).toBeInTheDocument();
  });

  it("shows the paths first and each copy's own version when it arrives", async () => {
    let answer!: (value: CopyVersion[]) => void;
    show({
      getKnownTools: async () => [rust, gh],
      getKnownToolVersions: () => new Promise((resolve) => { answer = resolve; }),
    });
    const region = await section();
    const row = async (name: string) => (await within(region).findByText(name)).closest("li") as HTMLElement;
    expect(await row("GitHub CLI")).toHaveTextContent("C:\\all\\gh.exe");
    expect(await row("GitHub CLI")).toHaveTextContent("Reading version…");
    answer([
      { path: "C:\\cargo\\rustc.exe", version: { status: "notRead", reason: "failed" }, details: null },
      { path: "C:\\all\\gh.exe", version: { status: "read", version: "2.108.0" }, details: null },
      { path: "C:\\mine\\gh.exe", version: { status: "read", version: "2.60.1" }, details: null },
    ]);
    expect(await within(region).findByText("2.108.0")).toBeInTheDocument();
    expect(await row("GitHub CLI")).toHaveTextContent(/Shadowed.*C:\\mine\\gh\.exe.*2\.60\.1/);
    expect(await row("Rust")).toHaveTextContent("could not be read");
    expect(region).not.toHaveTextContent("Reading version…");
  });

  it.each<[VersionNotReadReason, RegExp]>([
    ["notExe", /only runs \.exe files/],
    ["windowsApps", /WindowsApps/],
    ["downloads", /could download/],
    ["noSdk", /only runtimes/],
    ["noDefaultToolchain", /no default toolchain/],
    ["toolchainMissing", /is not installed/],
    ["defaultUnknown", /default toolchain is not known/],
    ["failed", /could not be read/],
  ])("says why a version is missing: %s", async (reason, text) => {
    show({
      getKnownTools: async () => [gh],
      getKnownToolVersions: async () => [
        { path: gh.effective.path, version: { status: "notRead", reason }, details: null },
        { path: gh.shadowed[0].path, version: { status: "read", version: "2.60.1" }, details: null },
      ],
    });
    expect(await within(await section()).findByText(text)).toBeInTheDocument();
    expect(within(await section()).getByText("2.60.1")).toBeInTheDocument();
  });

  const toolchain = (name: string, version: string, isDefault: boolean) => ({
    name,
    path: `C:\\rustup\\${name}`,
    version: { status: "read" as const, version },
    default: isDefault,
  });

  it("lists every Rust toolchain, marks the default and says projects can differ", async () => {
    show({
      getKnownTools: async () => [rust],
      getKnownToolVersions: async () => [
        {
          path: rust.effective.path,
          version: { status: "read", version: "1.100.1" },
          details: {
            kind: "rustToolchains",
            toolchains: [toolchain("stable-msvc", "1.100.1", true), { ...toolchain("mine", "", false), version: { status: "notRead", reason: "failed" } }],
            overriddenBy: null,
          },
        },
      ],
    });
    const list = await within(await section()).findByRole("list", { name: "Rust toolchains" });
    const [stable, mine] = within(list).getAllByRole("listitem");
    expect(stable).toHaveTextContent(/stable-msvc.*1\.100\.1.*Default/);
    expect(mine).toHaveTextContent(/mine.*could not be read/);
    expect(mine).not.toHaveTextContent("Default");
    expect(await section()).toHaveTextContent("rust-toolchain.toml");
    expect(await section()).not.toHaveTextContent("RUSTUP_TOOLCHAIN");
  });

  it("says that RUSTUP_TOOLCHAIN wins over the default", async () => {
    show({
      getKnownTools: async () => [rust],
      getKnownToolVersions: async () => [
        {
          path: rust.effective.path,
          version: { status: "read", version: "1.99.1" },
          details: { kind: "rustToolchains", toolchains: [toolchain("stable", "1.100.1", true), toolchain("1.99.1", "1.99.1", false)], overriddenBy: "1.99.1" },
        },
      ],
    });
    expect(await within(await section()).findByText(/RUSTUP_TOOLCHAIN is set to 1\.99\.1/)).toBeInTheDocument();
  });

  it("lists every .NET SDK and says global.json can choose another", async () => {
    const dotnet: KnownTool = { ...gh, id: "dotnet", name: ".NET SDK", shadowed: [] };
    show({
      getKnownTools: async () => [dotnet],
      getKnownToolVersions: async () => [
        {
          path: dotnet.effective.path,
          version: { status: "read", version: "10.0.405" },
          details: { kind: "dotnetSdks", sdks: [{ version: "10.0.405", path: "C:\\dotnet\\sdk" }, { version: "9.0.308", path: "C:\\dotnet\\sdk" }] },
        },
      ],
    });
    const list = await within(await section()).findByRole("list", { name: "Installed .NET SDKs" });
    expect(within(list).getAllByRole("listitem").map((item) => item.textContent)).toEqual(["10.0.405", "9.0.308"]);
    expect(await section()).toHaveTextContent("global.json");
  });

  it.each<[ManagedBy | null, string]>([
    [{ kind: "whichcraft" }, "Managed by Whichcraft"],
    [{ kind: "rustup" }, "Managed by rustup"],
    [{ kind: "scoop" }, "Managed by Scoop"],
    [{ kind: "chocolatey" }, "Managed by Chocolatey"],
    [{ kind: "winget" }, "Managed by winget"],
    [{ kind: "dotnetInstaller" }, "Installed by the .NET installer"],
    [{ kind: "program", name: "Docker Desktop" }, "Installed app: Docker Desktop"],
    [null, "Manager not known"],
  ])("says what manages a tool: %o", async (manager, text) => {
    show({
      getKnownTools: async () => [rust],
      getKnownToolManagers: async () => [{ path: rust.effective.path, manager }],
    });
    expect(await within(await section()).findByText(text)).toBeInTheDocument();
  });

  it("says what manages each copy, before the versions arrive", async () => {
    show({
      getKnownTools: async () => [gh],
      getKnownToolVersions: () => new Promise(() => {}),
      getKnownToolManagers: async () => [
        { path: gh.effective.path, manager: { kind: "program", name: "GitHub CLI" } },
        { path: gh.shadowed[0].path, manager: { kind: "scoop" } },
      ],
    });
    const list = within(await section());
    expect(await list.findByText("Installed app: GitHub CLI")).toBeInTheDocument();
    expect(list.getByText("Managed by Scoop")).toBeInTheDocument();
  });

  it("does not claim a manager when they could not be read", async () => {
    show({
      getKnownTools: async () => [rust],
      getKnownToolManagers: async () => {
        throw new Error("registry");
      },
    });
    expect(await within(await section()).findByText("Manager not known")).toBeInTheDocument();
  });

  it("lists the SDKs of a shadowed copy too", async () => {
    const dotnet: KnownTool = { ...gh, id: "dotnet", name: ".NET SDK" };
    show({
      getKnownTools: async () => [dotnet],
      getKnownToolVersions: async () => [
        { path: dotnet.effective.path, version: { status: "notRead", reason: "noSdk" }, details: null },
        {
          path: dotnet.shadowed[0].path,
          version: { status: "read", version: "10.0.405" },
          details: { kind: "dotnetSdks", sdks: [{ version: "10.0.405", path: "C:\\dotnet\\sdk" }] },
        },
      ],
    });
    const list = await within(await section()).findByRole("list", { name: "Installed .NET SDKs" });
    expect(list).toHaveTextContent("10.0.405");
  });

  it("keeps the rows and says so when no version could be read at all", async () => {
    show({
      getKnownTools: async () => [rust],
      getKnownToolVersions: async () => {
        throw new Error("no environment");
      },
    });
    expect(await within(await section()).findByText(/could not be read/)).toBeInTheDocument();
    expect(within(await section()).getByText("C:\\cargo\\rustc.exe")).toBeInTheDocument();
  });

  it("says when nothing was found", async () => {
    show({ getKnownTools: async () => [] });
    expect(await within(await section()).findByText("None of the other tools Whichcraft recognises are on PATH.")).toBeInTheDocument();
  });

  it("does not hold up the cards while it loads", async () => {
    show({ getKnownTools: () => new Promise(() => {}) });
    expect(await screen.findByRole("button", { name: /^Node\.js,.*22\.0\.0/ })).toBeInTheDocument();
    await waitFor(() => expect(screen.getByRole("button", { name: "Rescan" })).toHaveAttribute("aria-disabled", "false"));
    expect(within(await section()).getByText("Loading…")).toBeInTheDocument();
  });

  it("keeps the cards when it fails, and Rescan reads it again", async () => {
    const getKnownTools = vi
      .fn<() => Promise<KnownTool[]>>()
      .mockRejectedValueOnce(new Error("registry is locked"))
      .mockResolvedValue([rust]);
    show({ getKnownTools });
    expect(await within(await section()).findByRole("alert")).toHaveTextContent("registry is locked");
    expect(await screen.findByRole("button", { name: /^Node\.js,.*22\.0\.0/ })).toBeInTheDocument();
    await waitFor(() => expect(screen.getByRole("button", { name: "Rescan" })).toHaveAttribute("aria-disabled", "false"));
    await userEvent.click(screen.getByRole("button", { name: "Rescan" }));
    expect(await within(await section()).findByText("Rust")).toBeInTheDocument();
    expect(within(await section()).queryByRole("alert")).not.toBeInTheDocument();
  });
});
