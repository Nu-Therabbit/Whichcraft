import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { AppServicesProvider } from "../../composition/AppServicesContext";
import { UndoProvider } from "../../contexts/UndoContext";
import { splitWhichcraftApi } from "../../composition/appServices";
import { configureProductionServices } from "../../composition/createProductionServices";
import { WriteCoordinatorProvider } from "../../coordination/WriteCoordinatorContext";
import { shellNavigationHref } from "../../lib/shellNavigation";
import { fakeToolsRuntime, inst } from "../../test/toolsTestHarness";
import { DesktopShellApp } from "./DesktopShellApp";

const sdkMocks = {
  getSelectedAccount: async () => null,
  getEnvVars: async () => [],
  getPythonLauncherInfo: async () => ({
    launcherLines: [],
    launcherInstalled: false,
    storeStub: null,
    note: "",
  }),
  getAndroidInventory: async () => ({
    sdkRoot: null,
    rootSource: null,
    platforms: [],
    buildTools: [],
    ndk: [],
    platformTools: null,
    emulator: null,
    cmake: [],
  }),
  getMsvcInventory: async () => ({ instances: [], windowsSdks: [] }),
  getRecoveryStatus: async () => null,
  unfinishedUninstalls: async () => [],
  listProfiles: async () => [],
  profileStatus: async (p: { profile: unknown }) => ({
    profile: p.profile,
    matchesEffective: true,
    unavailable: [],
  }),
};

function renderDesktopShell(services: ReturnType<typeof splitWhichcraftApi>) {
  configureProductionServices(services);
  return render(
    <UndoProvider>
      <AppServicesProvider services={services}>
        <WriteCoordinatorProvider>
          <DesktopShellApp />
        </WriteCoordinatorProvider>
      </AppServicesProvider>
    </UndoProvider>,
  );
}

describe("desktop shell settings and install", () => {
  beforeEach(() => {
    configureProductionServices(null);
    window.history.replaceState(null, "", "/?presentation=desktop-shell");
  });

  it("saves scan roots and terminal, keeps previous store history, and lists old-store installs after store change", async () => {
    const oldStoreInstall = inst("java", "11.0.2", "D:\\old-store\\java\\11", {
      managed: true,
      effective: true,
      selected: true,
    });
    const listToolInstallations = vi.fn(async () => [oldStoreInstall]);
    const saveWhichcraftSettings = vi.fn(async (settings: unknown) => settings);
    const getWhichcraftSettings = vi.fn(async () => ({
      installStore: "D:\\old-store",
      scanRoots: ["C:\\scan"],
      terminal: "windows_terminal" as const,
      installStoreConfirmed: true,
      previousInstallStores: ["D:\\legacy-store"],
    }));
    const services = splitWhichcraftApi(
      fakeToolsRuntime({
        ...sdkMocks,
        getWhichcraftSettings,
        saveWhichcraftSettings,
        listToolInstallations,
      }).api,
    );
    window.history.replaceState(null, "", shellNavigationHref({ page: "tools" }));
    renderDesktopShell(services);

    const user = userEvent.setup();
    await screen.findByRole("button", { name: /^Java,/i });
    await waitFor(() => expect(getWhichcraftSettings).toHaveBeenCalled());
    await user.click(screen.getByRole("link", { name: /^settings/i }));
    await screen.findByTestId("shell-settings-ready");
    expect(screen.getByText("D:\\legacy-store")).toBeInTheDocument();

    await user.selectOptions(screen.getByRole("combobox", { name: /terminal/i }), "power_shell");
    await waitFor(() =>
      expect(saveWhichcraftSettings).toHaveBeenCalledWith(
        expect.objectContaining({ terminal: "power_shell" }),
      ),
    );

    await user.type(screen.getByRole("textbox", { name: /folder to scan/i }), "E:\\extra");
    await user.click(screen.getByRole("button", { name: /^add$/i }));
    await waitFor(() =>
      expect(saveWhichcraftSettings).toHaveBeenCalledWith(
        expect.objectContaining({ scanRoots: expect.arrayContaining(["C:\\scan", "E:\\extra"]) }),
      ),
    );

    const storeInput = screen.getByRole("textbox", { name: "Install folder" });
    await user.clear(storeInput);
    await user.type(storeInput, "E:\\new-store");
    await user.click(screen.getByRole("button", { name: /^save$/i }));

    await waitFor(() => expect(saveWhichcraftSettings).toHaveBeenCalled());
    await waitFor(() => expect(listToolInstallations.mock.calls.length).toBeGreaterThan(1));

    await user.click(screen.getByRole("link", { name: /^developer tools/i }));
    expect(
      await screen.findByRole("button", { name: /Java, Windows uses 11\.0\.2/i }),
    ).toBeInTheDocument();
  });

  it("rescans every tool after a scan folder is added, but not after the terminal changes", async () => {
    let scanRoots: string[] = [];
    const listToolInstallations = vi.fn(async () => []);
    const services = splitWhichcraftApi(
      fakeToolsRuntime({
        ...sdkMocks,
        getWhichcraftSettings: async () => ({
          installStore: "D:\\store",
          scanRoots,
          terminal: "windows_terminal" as const,
          installStoreConfirmed: true,
          previousInstallStores: [],
        }),
        saveWhichcraftSettings: vi.fn(async (settings: { scanRoots: string[] }) => {
          scanRoots = settings.scanRoots;
        }),
        listToolInstallations,
      }).api,
    );
    window.history.replaceState(null, "", shellNavigationHref({ page: "settings" }));
    renderDesktopShell(services);
    const user = userEvent.setup();
    await screen.findByTestId("shell-settings-ready");
    const goScans = () => listToolInstallations.mock.calls.filter(([tool]) => tool === "go").length;
    await waitFor(() => expect(goScans()).toBe(1));

    await user.selectOptions(screen.getByRole("combobox", { name: /terminal/i }), "cmd");
    await waitFor(() => expect(screen.getByRole("combobox", { name: /terminal/i })).toBeEnabled());
    expect(goScans()).toBe(1);

    await user.type(screen.getByRole("textbox", { name: /folder to scan/i }), "E:\\Dev");
    await user.click(screen.getByRole("button", { name: /^add$/i }));
    await waitFor(() => expect(goScans()).toBe(2));
  });

  it("summarizes the scanned inventory in the status bar", async () => {
    const services = splitWhichcraftApi(
      fakeToolsRuntime({
        ...sdkMocks,
        listToolInstallations: async (tool: string) =>
          tool === "node"
            ? [
                inst("node", "20.0.0", "C:\\node20", { effective: true, selected: true }),
                inst("node", "18.0.0", "C:\\node18", { available: false }),
              ]
            : [],
      }).api,
    );
    renderDesktopShell(services);

    const footer = await screen.findByRole("contentinfo");
    await waitFor(() =>
      expect(footer).toHaveTextContent(/2 installations across 6 tools · 1 unavailable/i),
    );
    expect(screen.getByTitle(/inventory of this pc is up to date/i)).toBeInTheDocument();
  });

  it("does not present a partly failed scan as an up-to-date PC", async () => {
    const services = splitWhichcraftApi(
      fakeToolsRuntime({
        ...sdkMocks,
        listToolInstallations: async (tool: string) => {
          if (tool === "go") throw new Error("scan root unreadable");
          return [];
        },
      }).api,
    );
    renderDesktopShell(services);

    const footer = await screen.findByRole("contentinfo");
    await waitFor(() => expect(footer).toHaveTextContent(/1 tool could not be scanned/i));
    expect(screen.getByTitle(/inventory is incomplete/i)).toBeInTheDocument();
    expect(screen.queryByTitle(/up to date/i)).not.toBeInTheDocument();
  });
});
