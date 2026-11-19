import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { AppServicesProvider } from "../../composition/AppServicesContext";
import { splitWhichcraftApi } from "../../composition/appServices";
import { UndoProvider } from "../../contexts/UndoContext";
import { WriteCoordinatorProvider } from "../../coordination/WriteCoordinatorContext";
import en from "../../locales/en.json";
import { fakeApi, inst } from "../../test/toolsTestHarness";
import type { CatalogTool, CatalogVersion, ManagedInstallation } from "../catalog/types";
import { DesktopShellApp } from "./DesktopShellApp";

const bun: CatalogTool = {
  short: "bun",
  aliases: ["bunjs"],
  backends: ["core:bun"],
  description: "JavaScript runtime",
  integrated: null,
  toolRef: { backend: "core:bun", distribution: null },
  distributions: [],
  unavailable: null,
};
const java: CatalogTool = {
  short: "java",
  aliases: [],
  backends: ["core:java"],
  description: "Java SDK",
  integrated: "java",
  toolRef: { backend: "java", distribution: "temurin" },
  distributions: ["temurin", "zulu"],
  unavailable: null,
};
const bunInstall: ManagedInstallation = {
  root: "C:\\store\\_mise\\data\\installs\\bun\\1.4.4",
  store: "C:\\store",
  version: "1.4.4",
  toolRef: { backend: "core:bun", distribution: null },
};
const release = (version: string): CatalogVersion => ({
  version,
  token: version,
  installedRoot: null,
});

function renderShell(overrides: Parameters<typeof fakeApi>[0] = {}) {
  const api = fakeApi({
    listCatalog: async () => [java, bun],
    catalogLatest: async () => ({}),
    catalogVersions: async () => [release("1.4.4")],
    catalogSize: async () => ({ downloadBytes: null, diskBytes: null }),
    getMiseStatus: async () => ({
      present: true,
      version: "2026.10.17",
      downloadBytes: 81_189_867,
      fetching: false,
      oldVersions: [],
    }),
    ...overrides,
  });
  render(
    <UndoProvider>
      <AppServicesProvider services={splitWhichcraftApi(api)}>
        <WriteCoordinatorProvider>
          <DesktopShellApp />
        </WriteCoordinatorProvider>
      </AppServicesProvider>
    </UndoProvider>,
  );
}

describe("desktop Catalog", () => {
  beforeEach(() => window.history.replaceState(null, "", "/"));

  it("waits for explicit engine download and retries a failed download", async () => {
    window.history.replaceState(null, "", "/?install=1");
    const user = userEvent.setup();
    const listCatalog = vi.fn().mockResolvedValueOnce(null).mockResolvedValue([bun]);
    const downloadCatalogEngine = vi
      .fn()
      .mockRejectedValueOnce(new Error("Offline"))
      .mockResolvedValue(undefined);
    const catalogVersions = vi.fn(async () => []);
    const catalogLatest = vi.fn().mockRejectedValue(new Error("Version index offline"));
    renderShell({ listCatalog, downloadCatalogEngine, catalogVersions, catalogLatest });
    expect(await screen.findByText(/77 MB/)).toBeInTheDocument();
    expect(window.location.search).toBe("?page=catalog");
    expect(downloadCatalogEngine).not.toHaveBeenCalled();
    expect(catalogVersions).not.toHaveBeenCalled();
    expect(catalogLatest).not.toHaveBeenCalled();
    await user.click(screen.getByRole("button", { name: "Download" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Offline");
    await user.click(screen.getByRole("button", { name: "Retry" }));
    expect(await screen.findByRole("button", { name: "Versions · bun" })).toBeInTheDocument();
    expect(screen.getByRole("cell", { name: en.catalog.not_checked })).toBeInTheDocument();
    expect(catalogVersions).not.toHaveBeenCalled();
    expect(catalogLatest).toHaveBeenCalledTimes(1);
  });

  it("searches aliases and restores the browse state and focus on return", async () => {
    const user = userEvent.setup();
    const catalogVersions = vi.fn(async () => [release("1.4.4")]);
    renderShell({ catalogVersions });
    await user.click(screen.getByRole("button", { name: en.desktop_shell.install_tool }));
    await user.click(await screen.findByRole("button", { name: en.catalog.filter_all }));
    await user.selectOptions(screen.getByRole("combobox", { name: en.catalog.backend }), "core");
    await user.selectOptions(
      screen.getByRole("combobox", { name: en.catalog.ecosystem }),
      "JavaScript / TypeScript",
    );
    await user.selectOptions(
      screen.getByRole("combobox", { name: en.catalog.type }),
      "package_manager",
    );
    const search = screen.getByRole("searchbox", { name: en.catalog.search_label });
    await user.type(search, "bunjs");
    expect(screen.queryByRole("rowheader", { name: "Java" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Versions · bun" }));
    expect(await screen.findByRole("button", { name: "1.4.4" })).toBeInTheDocument();
    expect(window.location.search).toBe("?page=catalog&tool=bun");
    await user.click(screen.getByRole("button", { name: en.catalog.back }));
    expect(await screen.findByRole("searchbox", { name: en.catalog.search_label })).toHaveValue(
      "bunjs",
    );
    expect(screen.getByRole("button", { name: en.catalog.filter_all })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    expect(screen.getByRole("combobox", { name: en.catalog.backend })).toHaveValue("core");
    expect(screen.getByRole("combobox", { name: en.catalog.ecosystem })).toHaveValue(
      "JavaScript / TypeScript",
    );
    expect(screen.getByRole("combobox", { name: en.catalog.type })).toHaveValue("package_manager");
    expect(screen.getByRole("button", { name: "Versions · bun" })).toHaveFocus();
    expect(screen.getByRole("cell", { name: "1.4.4" })).toBeInTheDocument();
  });

  it("prefills latest without a per-tool lookup and keeps all tools discoverable", async () => {
    const user = userEvent.setup();
    const ruff: CatalogTool = {
      short: "ruff",
      aliases: [],
      backends: ["aqua:astral-sh/ruff"],
      description: "Python linter and formatter",
      integrated: null,
      toolRef: null,
      distributions: [],
      unavailable: "unverifiedSource",
    };
    const other = Array.from(
      { length: 8 },
      (_, index): CatalogTool => ({
        ...ruff,
        short: `other-${index}`,
        description: `Other tool ${index}`,
      }),
    );
    const catalogLatest = vi.fn(async () => ({ bun: "1.4.4", ruff: "0.15.0" }));
    const catalogVersions = vi.fn(async () => []);
    renderShell({
      listCatalog: async () => [java, bun, ruff, ...other],
      listToolInstallations: async (tool) =>
        tool === "java" ? [inst("java", "21.0.1", "C:\\jdk21")] : [],
      otherTools: async () => [bunInstall],
      catalogLatest,
      catalogVersions,
    });
    await user.click(screen.getByRole("link", { name: "Catalog" }));
    expect(await screen.findByRole("cell", { name: "1.4.4" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: en.catalog.filter_installable })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    expect(screen.queryByRole("button", { name: "Details · ruff" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: en.catalog.filter_installed }));
    expect(await screen.findByRole("button", { name: "Versions · Java" })).toBeInTheDocument();
    expect(screen.getAllByText("1 installed")).toHaveLength(2);
    await user.click(screen.getByRole("button", { name: en.catalog.filter_all }));
    await user.selectOptions(screen.getByRole("combobox", { name: en.catalog.backend }), "aqua");
    await user.selectOptions(
      screen.getByRole("combobox", { name: en.catalog.ecosystem }),
      "Python",
    );
    await user.selectOptions(screen.getByRole("combobox", { name: en.catalog.type }), "formatter");
    expect(screen.getByText("1 result")).toBeInTheDocument();
    expect(screen.getByRole("cell", { name: "0.15.0" })).toBeInTheDocument();
    await user.selectOptions(screen.getByRole("combobox", { name: en.catalog.backend }), "core");
    expect(screen.getByText(en.catalog.no_tools)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: en.catalog.clear_filters }));
    await user.click(screen.getByRole("button", { name: en.catalog.next_page }));
    await user.click(screen.getByRole("button", { name: "Details · other-7" }));
    await user.click(screen.getByRole("button", { name: en.catalog.back }));
    expect(await screen.findByRole("button", { name: "Details · other-7" })).toHaveFocus();
    expect(screen.getByText("10–11 of 11")).toBeInTheDocument();
    expect(catalogVersions).not.toHaveBeenCalled();
    expect(catalogLatest).toHaveBeenCalledTimes(1);
  });

  it("keeps the installed tool in Other tools and reviews exact uninstall without applying a Selection", async () => {
    const user = userEvent.setup();
    let inventory: ManagedInstallation[] = [];
    const installCatalog = vi.fn(async () => {
      inventory = [bunInstall];
      return { status: "installed" as const, root: bunInstall.root };
    });
    const uninstallCatalog = vi.fn(async () => {
      inventory = [];
      return { status: "removed" as const };
    });
    const applyToolPlan = vi.fn();
    renderShell({
      installCatalog,
      uninstallCatalog,
      otherTools: async () => inventory,
      applyToolPlan,
    });
    await user.click(screen.getByRole("link", { name: "Catalog" }));
    await user.click(await screen.findByRole("button", { name: "Versions · bun" }));
    await user.click(await screen.findByRole("button", { name: "1.4.4" }));
    await user.click(screen.getByRole("button", { name: "Install", exact: true }));
    await user.click(await screen.findByRole("button", { name: en.catalog.view_installation }));
    expect(installCatalog).toHaveBeenCalledWith({
      short: "bun",
      distribution: null,
      version: "1.4.4",
      store: "C:\\store",
    });
    const otherTools = await screen.findByRole("region", { name: en.catalog.other_tools });
    const uninstall = await within(otherTools).findByRole("button", {
      name: en.tools.uninstall_button,
    });
    expect(within(otherTools).queryByRole("button", { name: /^use$/i })).not.toBeInTheDocument();
    await user.click(uninstall);
    const review = await screen.findByRole("dialog", { name: en.catalog.review_uninstall });
    expect(within(review).getByText(bunInstall.root)).toBeInTheDocument();
    await user.click(within(review).getByRole("button", { name: en.tools.uninstall_button }));
    const removed = await within(otherTools).findByText(en.catalog.removed);
    expect(removed).toBeInTheDocument();
    // Focus moves to the outcome once the review closes, not back to a vanished row.
    await waitFor(() => expect(removed).toHaveFocus());
    expect(uninstallCatalog).toHaveBeenCalledWith(bunInstall);
    expect(applyToolPlan).not.toHaveBeenCalled();
  });

  it("reports the newest stable Python version while leaving prereleases selectable", async () => {
    const user = userEvent.setup();
    const python: CatalogTool = {
      ...java,
      short: "python",
      integrated: "python",
      backends: ["core:python"],
      toolRef: { backend: "python", distribution: "cpython" },
      distributions: ["cpython", "pypy"],
    };
    renderShell({
      listCatalog: async () => [python],
      catalogVersions: async () => [release("3.15.2"), release("3.16.0a1")],
    });
    await user.click(screen.getByRole("link", { name: "Catalog" }));
    await user.click(await screen.findByRole("button", { name: "Versions · Python" }));
    expect(await screen.findByRole("button", { name: "3.16.0a1" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: en.catalog.back }));
    expect(await screen.findByRole("cell", { name: "3.15.2" })).toBeInTheDocument();
  });

  it("drops a previous distribution response and closes back to the Java sheet after retry", async () => {
    const user = userEvent.setup();
    const old = inst("java", "21.0.1", "C:\\jdk21", { selected: true, effective: true });
    const fresh = inst("java", "21.0.13", "C:\\store\\zulu", { managed: true });
    let ready = false;
    let finishTemurin!: (rows: CatalogVersion[]) => void;
    const temurin = new Promise<CatalogVersion[]>((resolve) => {
      finishTemurin = resolve;
    });
    const installCatalog = vi
      .fn()
      .mockResolvedValueOnce({ status: "failed", reason: "network", message: "offline" })
      .mockImplementation(async () => {
        ready = true;
        return { status: "installed", root: fresh.root };
      });
    renderShell({
      listToolInstallations: async (tool) =>
        tool === "java" ? (ready ? [old, fresh] : [old]) : [],
      catalogVersions: async (_short, distribution) =>
        distribution === "temurin" ? temurin : [release("zulu-21.54.109.0")],
      installCatalog,
    });
    await user.click(await screen.findByRole("button", { name: /^Java$/ }));
    await user.click(await screen.findByRole("button", { name: en.desktop_shell.install_another }));
    const picker = await screen.findByRole("dialog", { name: en.catalog.add_version });
    await user.selectOptions(
      await within(picker).findByRole("combobox", { name: en.catalog.distribution }),
      "zulu",
    );
    const zulu = await within(picker).findByRole("button", { name: "zulu-21.54.109.0" });
    await act(async () => finishTemurin([release("temurin-21.0.13")]));
    expect(
      within(picker).queryByRole("button", { name: "temurin-21.0.13" }),
    ).not.toBeInTheDocument();
    await user.click(zulu);
    await user.click(within(picker).getByRole("button", { name: "Install", exact: true }));
    expect(await within(picker).findByRole("alert")).toHaveTextContent(en.catalog.failure_network);
    await user.click(within(picker).getByRole("button", { name: en.catalog.retry }));
    await waitFor(() =>
      expect(
        screen.queryByRole("dialog", { name: en.catalog.add_version }),
      ).not.toBeInTheDocument(),
    );
    expect(await screen.findByText("21.0.13", { exact: false })).toBeInTheDocument();
    expect(window.location.search).toBe("");
  });
  it("opens Catalog with only the registry read: no versions, sizes, installs or engine download", async () => {
    const catalogVersions = vi.fn(async () => []);
    const catalogSize = vi.fn(async () => ({ downloadBytes: null, diskBytes: null }));
    const installCatalog = vi.fn();
    const downloadCatalogEngine = vi.fn();
    window.history.replaceState(null, "", "/?page=catalog");
    renderShell({ catalogVersions, catalogSize, installCatalog, downloadCatalogEngine });
    expect(await screen.findByRole("button", { name: "Versions · bun" })).toBeInTheDocument();
    expect(catalogVersions).not.toHaveBeenCalled();
    expect(catalogSize).not.toHaveBeenCalled();
    expect(installCatalog).not.toHaveBeenCalled();
    expect(downloadCatalogEngine).not.toHaveBeenCalled();
  });

  it("labels the integrated rows and not the additional ones", async () => {
    window.history.replaceState(null, "", "/?page=catalog");
    renderShell();
    const javaRow = (await screen.findByRole("rowheader", { name: /^Java(?!Script)/ })).closest("tr") as HTMLElement;
    const bunRow = (await screen.findByRole("rowheader", { name: /^bun/ })).closest("tr") as HTMLElement;
    expect(within(javaRow).getByText(en.catalog.integrated)).toBeInTheDocument();
    expect(within(bunRow).queryByText(en.catalog.integrated)).not.toBeInTheDocument();
  });

  it("restores the scroll position of the browse table after a version view", async () => {
    const user = userEvent.setup();
    window.history.replaceState(null, "", "/?page=catalog");
    renderShell();
    const open = await screen.findByRole("button", { name: "Versions · bun" });
    const scroller = open.closest(".shell-scroll") as HTMLElement;
    scroller.scrollTop = 240;
    scroller.dispatchEvent(new Event("scroll", { bubbles: true }));
    await user.click(open);
    await screen.findByRole("button", { name: "1.4.4" });
    await user.click(screen.getByRole("button", { name: en.catalog.back }));
    const again = await screen.findByRole("button", { name: "Versions · bun" });
    await waitFor(() => expect((again.closest(".shell-scroll") as HTMLElement).scrollTop).toBe(240));
  });

  it("blocks a second submission while an install is running", async () => {
    const user = userEvent.setup();
    let finish!: (result: { status: "installed"; root: string }) => void;
    const installCatalog = vi.fn(
      () => new Promise<{ status: "installed"; root: string }>((resolve) => { finish = resolve; }),
    );
    window.history.replaceState(null, "", "/?page=catalog&tool=bun");
    renderShell({ installCatalog, getSettings: async () => ({ installStoreConfirmed: true }) as never });
    await user.click(await screen.findByRole("button", { name: "1.4.4" }));
    const install = await screen.findByRole("button", { name: "Install", exact: true });
    await user.click(install);
    await waitFor(() => expect(installCatalog).toHaveBeenCalledTimes(1));
    const busy = await screen.findByRole("button", { name: en.tools.install.installing });
    expect(busy).toBeDisabled();
    await user.click(busy);
    expect(installCatalog).toHaveBeenCalledTimes(1);
    await act(async () => finish({ status: "installed", root: String.raw`C:\store\bun` }));
  });
  it("returns to an unchanged Java sheet when the picker dialog is cancelled", async () => {
    const user = userEvent.setup();
    const old = inst("java", "21.0.1", String.raw`C:\jdk21`, { selected: true, effective: true });
    const installCatalog = vi.fn();
    renderShell({
      listToolInstallations: async (tool) => (tool === "java" ? [old] : []),
      installCatalog,
    });
    await user.click(await screen.findByRole("button", { name: /^Java$/ }));
    await user.click(await screen.findByRole("button", { name: en.desktop_shell.install_another }));
    await screen.findByRole("dialog", { name: en.catalog.add_version });
    const before = window.location.search;
    await user.keyboard("{Escape}");
    await waitFor(() =>
      expect(screen.queryByRole("dialog", { name: en.catalog.add_version })).not.toBeInTheDocument(),
    );
    expect(installCatalog).not.toHaveBeenCalled();
    expect(window.location.search).toBe(before);
    expect(screen.getByRole("button", { name: en.desktop_shell.install_another })).toBeInTheDocument();
  });

  it("lists two distributions of one Java major and never switches to the new install by itself", async () => {
    const user = userEvent.setup();
    const temurin = inst("java", "21.0.13", String.raw`C:\store\temurin-21.0.13`, { managed: true, selected: true, effective: true });
    const zulu = { ...inst("java", "21.0.13", String.raw`C:\store\zulu-21.54.109.0`, { managed: true }), vendor: "Azul Systems, Inc." };
    const planToolApply = vi.fn();
    const applyToolPlan = vi.fn();
    let ready = false;
    renderShell({
      listToolInstallations: async (tool) => (tool === "java" ? (ready ? [temurin, zulu] : [temurin]) : []),
      catalogVersions: async () => [release("zulu-21.54.109.0")],
      installCatalog: async () => {
        ready = true;
        return { status: "installed", root: zulu.root };
      },
      planToolApply,
      applyToolPlan,
      getSettings: async () => ({ installStoreConfirmed: true }) as never,
    });
    await user.click(await screen.findByRole("button", { name: /^Java$/ }));
    await user.click(await screen.findByRole("button", { name: en.desktop_shell.install_another }));
    const picker = await screen.findByRole("dialog", { name: en.catalog.add_version });
    await user.selectOptions(
      await within(picker).findByRole("combobox", { name: en.catalog.distribution }),
      "zulu",
    );
    await user.click(await within(picker).findByRole("button", { name: "zulu-21.54.109.0" }));
    await user.click(within(picker).getByRole("button", { name: "Install", exact: true }));
    await waitFor(() =>
      expect(screen.queryByRole("dialog", { name: en.catalog.add_version })).not.toBeInTheDocument(),
    );
    expect(await screen.findByText("Azul Systems, Inc.", { exact: false })).toBeInTheDocument();
    expect(screen.getAllByText("Eclipse Adoptium", { exact: false }).length).toBeGreaterThan(0);
    expect(planToolApply).not.toHaveBeenCalled();
    expect(applyToolPlan).not.toHaveBeenCalled();
  });
});
