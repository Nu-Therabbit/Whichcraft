import { useCallback, useEffect, useMemo, useReducer, useRef } from "react";
import type { WriteCoordinatorFacade } from "../../coordination/createWriteCoordinator";
import type { EnvironmentApi } from "../environment/api";
import type { ToolsApi } from "../tools/api";
import type { ToolKind } from "../tools/types";
import { OVERVIEW_TOOL_KINDS } from "./overviewTools";
import {
  initialToolsOverview,
  reduceToolsOverview,
  type ToolsOverviewModel,
} from "./toolsOverviewReduce";

export type { ToolOverviewSlice } from "./toolsOverviewReduce";

export type ToolsOverviewState = ToolsOverviewModel & {
  setQuery: (value: string) => void;
  selectTool: (tool: ToolKind | null) => void;
  closeDetail: () => void;
  rescan: (refreshCatalog?: boolean) => Promise<void>;
};

type ActiveScan = { generation: number; accountToken: string };

const RETIRED_SCAN: ActiveScan = { generation: 0, accountToken: "" };

function resultStillValid(
  generation: number,
  accountToken: string,
  requestId: number,
  scan: ActiveScan,
): boolean {
  if (generation !== requestId) return false;
  if (scan.generation === 0) return false;
  return generation === scan.generation && accountToken === scan.accountToken;
}

/** Loads every overview tool's inventory; the reducer owns state, these effects own the API calls. */
export function useToolsOverview(
  tools: ToolsApi,
  environment: EnvironmentApi,
  coordination?: WriteCoordinatorFacade,
): ToolsOverviewState {
  const [model, dispatch] = useReducer(reduceToolsOverview, undefined, initialToolsOverview);

  const requestId = useRef(0);
  const managersRequestId = useRef(0);
  const activeScan = useRef<ActiveScan>(RETIRED_SCAN);

  const loadTool = useCallback(
    async (tool: ToolKind, generation: number, accountToken: string, refreshCatalog = false) => {
      dispatch({ type: "toolScanStarted", tool, generation });
      const coordBinding = coordination?.beginRead({ kind: "overview-inventory", tool });
      const stillCurrent = () =>
        !(coordBinding && coordination && !coordination.isReadCurrent(coordBinding)) &&
        resultStillValid(generation, accountToken, requestId.current, activeScan.current);
      try {
        const installations = await (refreshCatalog ? tools.listToolInstallations(tool, true) : tools.listToolInstallations(tool));
        dispatch(
          stillCurrent()
            ? { type: "toolScanned", tool, generation, accountToken, installations }
            : { type: "toolScanDiscarded", tool, generation },
        );
      } catch (err) {
        dispatch(
          stillCurrent()
            ? { type: "toolScanFailed", tool, generation, accountToken, error: String(err) }
            : { type: "toolScanDiscarded", tool, generation },
        );
      }
    },
    [coordination, tools],
  );

  const loadKnownManagers = useCallback(
    async (generation: number) => {
      // One rescan can ask twice, so the generation alone does not tell which answer is newest.
      const request = ++managersRequestId.current;
      const isNewest = () => generation === requestId.current && request === managersRequestId.current;
      try {
        const managers = await tools.getKnownToolManagers();
        if (isNewest()) dispatch({ type: "knownManagersRead", managers });
      } catch {
        if (isNewest()) dispatch({ type: "knownManagersFailed" });
      }
    },
    [tools],
  );

  const loadKnownTools = useCallback(
    async (generation: number) => {
      dispatch({ type: "knownToolsStarted" });
      try {
        const found = await tools.getKnownTools();
        if (generation !== requestId.current) return;
        dispatch({ type: "knownToolsRead", tools: found });
        if (found.length === 0) return;
        void loadKnownManagers(generation);
      } catch (err) {
        if (generation === requestId.current) dispatch({ type: "knownToolsFailed", error: String(err) });
        return;
      }
      try {
        const versions = await tools.getKnownToolVersions();
        if (generation === requestId.current) dispatch({ type: "knownVersionsRead", versions });
      } catch {
        if (generation === requestId.current) dispatch({ type: "knownVersionsFailed" });
      }
    },
    [loadKnownManagers, tools],
  );

  const rescan = useCallback(async (refreshCatalog = false) => {
    const generation = ++requestId.current;
    dispatch({ type: "scanStarted" });
    void loadKnownTools(generation);

    let accountToken: string;
    try {
      const selected = await environment.getSelectedAccount();
      if (generation !== requestId.current) {
        dispatch({ type: "scanSuperseded" });
        return;
      }
      accountToken = selected?.sid ?? "local";
      coordination?.notifyAccountContextChanged(selected?.sid ?? null);
    } catch (err) {
      if (generation !== requestId.current) return;
      activeScan.current = RETIRED_SCAN;
      dispatch({ type: "accountFailed", message: String(err) });
      return;
    }

    if (generation !== requestId.current) {
      dispatch({ type: "scanSuperseded" });
      return;
    }

    activeScan.current = { generation, accountToken };

    dispatch({ type: "sdkScanStarted" });
    const [python, android, msvc] = await Promise.allSettled([
      tools.getPythonLauncherInfo(),
      tools.getAndroidInventory(),
      tools.getMsvcInventory(),
    ]);
    if (generation !== requestId.current) {
      dispatch({ type: "scanSuperseded" });
      return;
    }
    dispatch({
      type: "sdkScanned",
      pythonInfo: python.status === "fulfilled" ? python.value : null,
      android: android.status === "fulfilled" ? android.value : null,
      msvc: msvc.status === "fulfilled" ? msvc.value : null,
      incomplete: [python, android, msvc].some((result) => result.status === "rejected"),
    });

    const [first, ...remaining] = OVERVIEW_TOOL_KINDS;
    if (refreshCatalog) await loadTool(first, generation, accountToken, true);
    if (generation !== requestId.current) return;
    // The first answer may have come from uninstall entries read before this refresh.
    if (refreshCatalog) void loadKnownManagers(generation);
    await Promise.all((refreshCatalog ? remaining : OVERVIEW_TOOL_KINDS).map((tool) => loadTool(tool, generation, accountToken)));
    if (generation === requestId.current) dispatch({ type: "scanFinished" });
  }, [coordination, environment, loadKnownManagers, loadKnownTools, loadTool, tools]);

  useEffect(() => {
    void rescan();
  }, [rescan]);

  const actions = useMemo(
    () => ({
      setQuery: (query: string) => dispatch({ type: "queryChanged", query }),
      selectTool: (tool: ToolKind | null) => dispatch({ type: "toolSelected", tool }),
      closeDetail: () => dispatch({ type: "detailClosed" }),
    }),
    [],
  );

  return { ...model, ...actions, rescan };
}
