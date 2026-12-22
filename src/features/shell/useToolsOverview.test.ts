import { act, renderHook, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { createWriteCoordinator } from "../../coordination/createWriteCoordinator";
import type { EnvironmentApi } from "../environment/api";
import type { ToolsApi } from "../tools/api";
import type { CopyManager, CopyVersion, KnownTool, ToolInstallationView } from "../tools/types";
import { inst } from "../../test/toolsTestHarness";
import { OVERVIEW_TOOL_KINDS } from "./overviewTools";
import { useToolsOverview } from "./useToolsOverview";

function makeEnvironment(overrides: Partial<EnvironmentApi> = {}): EnvironmentApi {
  return {
    getEnvVars: vi.fn(),
    getUnsupportedEnvValues: vi.fn(),
    setEnvVar: vi.fn(),
    deleteEnvVar: vi.fn(),
    applyEnvChanges: vi.fn(),
    createSnapshot: vi.fn(),
    listSnapshots: vi.fn(),
    renameSnapshot: vi.fn(),
    deleteSnapshot: vi.fn(),
    validatePaths: vi.fn(),
    getRegistrySnapshot: vi.fn(),
    exportVars: vi.fn(),
    exportCustomVars: vi.fn(),
    parseImport: vi.fn(),
    getPathStatus: vi.fn(),
    getPathProposal: vi.fn(),
    checkCommand: vi.fn(),
    listLocalAccounts: vi.fn(),
    selectAccount: vi.fn(),
    getSelectedAccount: vi.fn(),
    onApplyProgress: vi.fn(),
    ...overrides,
  };
}

type Deferred = { resolve: (value: CopyManager[]) => void; reject: (reason: Error) => void };

function makeTools(overrides: Partial<ToolsApi> = {}): ToolsApi {
  return {
    listToolInstallations: vi.fn(async () => []),
    getPythonLauncherInfo: vi.fn(async () => ({
      launcherLines: [],
      launcherInstalled: false,
      storeStub: null,
      note: "",
    })),
    getAndroidInventory: vi.fn(async () => ({
      sdkRoot: null,
      rootSource: null,
      platforms: [],
      buildTools: [],
      ndk: [],
      platformTools: null,
      emulator: null,
      cmake: [],
    })),
    getMsvcInventory: vi.fn(async () => ({ instances: [], windowsSdks: [] })),
    getKnownTools: vi.fn(async () => []),
    getKnownToolVersions: vi.fn(async () => []),
    getKnownToolManagers: vi.fn(async () => []),
    ...overrides,
  } as ToolsApi;
}

describe("useToolsOverview rescan identity", () => {
  it("bypasses the catalog cache once for an explicit rescan", async () => {
    let registryVersion = "20.0.0";
    let cachedVersion = registryVersion;
    const listToolInstallations = vi.fn(async (tool: Parameters<ToolsApi["listToolInstallations"]>[0], refreshCatalog?: boolean) => {
      if (refreshCatalog) cachedVersion = registryVersion;
      return [inst(tool, cachedVersion, "C:/tool")];
    });
    const tools = makeTools({ listToolInstallations });
    const environment = makeEnvironment({ getSelectedAccount: async () => null });
    const { result } = renderHook(() => useToolsOverview(tools, environment));
    await waitFor(() => expect(result.current.byTool.node.installations[0]?.version).toBe("20.0.0"));
    registryVersion = "22.0.0";
    await act(() => result.current.rescan(true));
    expect(result.current.byTool.node.installations[0]?.version).toBe("22.0.0");
    expect(listToolInstallations.mock.calls.filter(([, refresh]) => refresh)).toHaveLength(1);
  });

  it("drops stale inventory when a newer rescan wins and clears abandoned loading", async () => {
    let unblockFirstAccount!: (value: { sid: string } | null) => void;
    let unblockStaleJava!: (value: ToolInstallationView[]) => void;

    const getSelectedAccount = vi
      .fn()
      .mockImplementationOnce(
        () =>
          new Promise<{ sid: string } | null>((resolve) => {
            unblockFirstAccount = resolve;
          }),
      )
      .mockImplementation(async () => ({ sid: "account-new" }));

    let javaLoads = 0;
    const listToolInstallations = vi.fn(async (tool: string) => {
      if (tool === "java") {
        javaLoads += 1;
        if (javaLoads === 1) {
          return new Promise<ToolInstallationView[]>((resolve) => {
            unblockStaleJava = resolve;
          });
        }
      }
      return [];
    });

    const environment = makeEnvironment({ getSelectedAccount });
    const toolsApi = makeTools({ listToolInstallations });

    const { result } = renderHook(() => useToolsOverview(toolsApi, environment));

    await act(async () => {
      unblockFirstAccount({ sid: "account-old" });
    });

    await waitFor(() => {
      expect(result.current.byTool.java.inFlightRequestId).toBe(1);
    });

    await act(async () => {
      await result.current.rescan();
    });

    await waitFor(() => {
      expect(result.current.byTool.java.boundAccountToken).toBe("account-new");
      expect(result.current.byTool.java.loading).toBe(false);
      expect(result.current.byTool.java.installations).toEqual([]);
    });

    await act(async () => {
      unblockStaleJava([
        {
          tool: "java",
          vendor: "Stale",
          version: "1.0",
          root: "C:\\stale",
          managed: false,
          effective: true,
          selected: true,
          available: true,
          installerKind: "folder_only",
          mismatchReason: null,
        },
      ]);
    });

    await waitFor(() => {
      expect(result.current.byTool.java.boundAccountToken).toBe("account-new");
      expect(result.current.byTool.java.installations).toEqual([]);
      expect(result.current.byTool.java.loading).toBe(false);
    });

    expect(OVERVIEW_TOOL_KINDS.every((tool) => !result.current.byTool[tool].loading)).toBe(true);
  });

  it("keeps account error when a stale list resolves after a newer account failure", async () => {
    let unblockStaleJava!: (value: ToolInstallationView[]) => void;

    const getSelectedAccount = vi
      .fn()
      .mockImplementationOnce(async () => ({ sid: "account-old" }))
      .mockImplementationOnce(async () => {
        throw new Error("account read failed on retry");
      });

    let javaLoads = 0;
    const listToolInstallations = vi.fn(async (tool: string) => {
      if (tool === "java") {
        javaLoads += 1;
        if (javaLoads === 1) {
          return new Promise<ToolInstallationView[]>((resolve) => {
            unblockStaleJava = resolve;
          });
        }
      }
      return [];
    });

    const environment = makeEnvironment({ getSelectedAccount });
    const toolsApi = makeTools({ listToolInstallations });

    const { result } = renderHook(() => useToolsOverview(toolsApi, environment));

    await waitFor(() => {
      expect(result.current.byTool.java.inFlightRequestId).toBe(1);
    });

    await act(async () => {
      await result.current.rescan();
    });

    await waitFor(() => {
      expect(result.current.accountError).toMatch(/account read failed on retry/);
      expect(result.current.sdkLoading).toBe(false);
      expect(result.current.byTool.java.error).toMatch(/account read failed on retry/);
    });

    await act(async () => {
      unblockStaleJava([
        {
          tool: "java",
          vendor: "Stale",
          version: "9.9",
          root: "C:\\stale-after-account-fail",
          managed: false,
          effective: true,
          selected: true,
          available: true,
          installerKind: "folder_only",
          mismatchReason: null,
        },
      ]);
    });

    await waitFor(() => {
      expect(result.current.accountError).toMatch(/account read failed on retry/);
      expect(result.current.byTool.java.installations).toEqual([]);
      expect(result.current.byTool.java.error).toMatch(/account read failed on retry/);
      expect(result.current.byTool.java.boundRequestId).toBe(0);
    });
  });

  it("does not discard overview inventory when a tools-panel reload starts for the same tool", async () => {
    const coordination = createWriteCoordinator();
    let unblockJava!: (value: ToolInstallationView[]) => void;
    let javaLoads = 0;
    const listToolInstallations = vi.fn(async (tool: string) => {
      if (tool === "java") {
        javaLoads += 1;
        if (javaLoads === 1) {
          return new Promise<ToolInstallationView[]>((resolve) => {
            unblockJava = resolve;
          });
        }
      }
      return [];
    });
    const environment = makeEnvironment({ getSelectedAccount: vi.fn(async () => null) });
    const toolsApi = makeTools({ listToolInstallations });

    const { result } = renderHook(() => useToolsOverview(toolsApi, environment, coordination));

    await waitFor(() => {
      expect(result.current.byTool.java.inFlightRequestId).toBe(1);
    });

    coordination.beginToolsRead("java");

    const fresh = inst("java", "21.0.2", "C:\\jdk21", { effective: true, selected: true });
    await act(async () => {
      unblockJava([fresh]);
    });

    await waitFor(() => {
      expect(result.current.byTool.java.installations).toEqual([fresh]);
      expect(result.current.byTool.java.loading).toBe(false);
    });
  });

  it("drops overview inventory when tools revision advances before the list returns", async () => {
    const coordination = createWriteCoordinator();
    let unblockJava!: (value: ToolInstallationView[]) => void;
    const listToolInstallations = vi.fn(async (tool: string) => {
      if (tool === "java") {
        return new Promise<ToolInstallationView[]>((resolve) => {
          unblockJava = resolve;
        });
      }
      return [];
    });
    const environment = makeEnvironment({ getSelectedAccount: vi.fn(async () => null) });
    const toolsApi = makeTools({ listToolInstallations });

    const { result } = renderHook(() => useToolsOverview(toolsApi, environment, coordination));

    await waitFor(() => {
      expect(result.current.byTool.java.inFlightRequestId).toBe(1);
    });

    coordination.invalidate(["tools-installations", "shell-overview"]);

    await act(async () => {
      unblockJava([inst("java", "stale", "C:\\stale", { effective: true, selected: true })]);
    });

    await waitFor(() => {
      expect(result.current.byTool.java.installations).toEqual([]);
      expect(result.current.byTool.java.loading).toBe(false);
    });
  });

  it("asks for versions once the newest list is known and drops an older answer", async () => {
    const tool: KnownTool = {
      id: "gh",
      name: "GitHub CLI",
      commands: ["gh"],
      effective: { path: "C:\\gh.exe", directory: "C:\\", target: null },
      shadowed: [],
    };
    const answer = (version: string): CopyVersion[] => [{ path: "C:\\gh.exe", version: { status: "read", version }, details: null }];
    let finishFirst!: (value: CopyVersion[]) => void;
    const getKnownToolVersions = vi
      .fn<() => Promise<CopyVersion[]>>()
      .mockImplementationOnce(() => new Promise((resolve) => { finishFirst = resolve; }))
      .mockResolvedValue(answer("2.0.0"));
    const toolsApi = makeTools({ getKnownTools: vi.fn(async () => [tool]), getKnownToolVersions });
    const environment = makeEnvironment({ getSelectedAccount: async () => null });
    const { result } = renderHook(() => useToolsOverview(toolsApi, environment));
    await waitFor(() => expect(getKnownToolVersions).toHaveBeenCalledTimes(1));
    expect(result.current.known).toMatchObject({ tools: [tool], versions: null });
    await act(() => result.current.rescan());
    await waitFor(() => expect(result.current.known.versions).toEqual({ "C:\\gh.exe": answer("2.0.0")[0] }));
    await act(async () => finishFirst(answer("1.0.0")));
    expect(result.current.known.versions).toEqual({ "C:\\gh.exe": answer("2.0.0")[0] });
  });

  it("reads the managers again once a rescan has refreshed the uninstall entries", async () => {
    const tool: KnownTool = {
      id: "gh",
      name: "GitHub CLI",
      commands: ["gh"],
      effective: { path: "C:\\gh.exe", directory: "C:\\", target: null },
      shadowed: [],
    };
    const environment = makeEnvironment({ getSelectedAccount: async () => null });
    let refreshed = false;
    const base = makeTools();
    const listToolInstallations = vi.fn((async (kind, refreshCatalog) => {
      if (refreshCatalog) refreshed = true;
      return base.listToolInstallations(kind);
    }) as typeof base.listToolInstallations);
    const toolsApi = makeTools({
      getKnownTools: vi.fn(async () => [tool]),
      listToolInstallations,
      getKnownToolManagers: vi.fn(async () => [{ path: "C:\\gh.exe", manager: refreshed ? { kind: "winget" as const } : null }]),
    });
    const { result } = renderHook(() => useToolsOverview(toolsApi, environment));
    await waitFor(() => expect(result.current.known.managers).toEqual({ "C:\\gh.exe": null }));
    await act(async () => result.current.rescan(true));
    await waitFor(() => expect(result.current.known.managers).toEqual({ "C:\\gh.exe": { kind: "winget" } }));
  });

  it.each([
    ["succeeds", (finish: Deferred) => finish.resolve([{ path: "C:\\gh.exe", manager: null }])],
    ["fails", (finish: Deferred) => finish.reject(new Error("registry"))],
  ])("keeps the refreshed managers when the read before the refresh %s last", async (_name, end) => {
    const tool: KnownTool = {
      id: "gh",
      name: "GitHub CLI",
      commands: ["gh"],
      effective: { path: "C:\\gh.exe", directory: "C:\\", target: null },
      shadowed: [],
    };
    const before = {} as Deferred;
    const getKnownToolManagers = vi
      .fn<() => Promise<CopyManager[]>>()
      .mockResolvedValueOnce([])
      .mockImplementationOnce(() => new Promise((resolve, reject) => Object.assign(before, { resolve, reject })))
      .mockResolvedValue([{ path: "C:\\gh.exe", manager: { kind: "winget" } }]);
    const toolsApi = makeTools({ getKnownTools: vi.fn(async () => [tool]), getKnownToolManagers });
    const environment = makeEnvironment({ getSelectedAccount: async () => null });
    const { result } = renderHook(() => useToolsOverview(toolsApi, environment));
    await waitFor(() => expect(result.current.known.managers).toEqual({}));
    await act(async () => result.current.rescan(true));
    const refreshed = { "C:\\gh.exe": { kind: "winget" } };
    await waitFor(() => expect(result.current.known.managers).toEqual(refreshed));
    await act(async () => end(before));
    expect(result.current.known.managers).toEqual(refreshed);
  });

  it("does not ask for versions when no known tool is on PATH", async () => {
    const tools = makeTools();
    const environment = makeEnvironment({ getSelectedAccount: async () => null });
    const { result } = renderHook(() => useToolsOverview(tools, environment));
    await waitFor(() => expect(result.current.rescanning).toBe(false));
    expect(tools.getKnownToolVersions).not.toHaveBeenCalled();
  });

  it("keeps the newest known tools when an older read finishes last", async () => {
    const known = (id: string): KnownTool => ({
      id,
      name: id,
      commands: [id],
      effective: { path: `C:\\${id}.exe`, directory: "C:\\", target: null },
      shadowed: [],
    });
    let finishFirst!: (value: KnownTool[]) => void;
    const getKnownTools = vi
      .fn<() => Promise<KnownTool[]>>()
      .mockImplementationOnce(() => new Promise((resolve) => { finishFirst = resolve; }))
      .mockResolvedValue([known("new")]);
    const environment = makeEnvironment({ getSelectedAccount: vi.fn(async () => null) });
    const toolsApi = makeTools({ getKnownTools });
    const { result } = renderHook(() => useToolsOverview(toolsApi, environment));

    await act(() => result.current.rescan());
    await waitFor(() => expect(result.current.known.tools).toEqual([known("new")]));
    await act(async () => finishFirst([known("old")]));
    expect(result.current.known).toMatchObject({ tools: [known("new")], loading: false, error: null });
  });

  it("surfaces account read failures instead of assuming local context", async () => {
    const getSelectedAccount = vi.fn(async () => {
      throw new Error("account hive unavailable");
    });
    const environment = makeEnvironment({ getSelectedAccount });
    const toolsApi = makeTools();

    const { result } = renderHook(() => useToolsOverview(toolsApi, environment));

    await waitFor(() => {
      expect(result.current.accountError).toMatch(/account hive unavailable/);
      expect(result.current.byTool.java.error).toMatch(/account hive unavailable/);
      expect(result.current.byTool.java.loading).toBe(false);
    });
  });
});
