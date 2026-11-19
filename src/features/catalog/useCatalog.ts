import { useCallback, useEffect, useReducer, useRef } from "react";
import type { WriteCoordinatorFacade } from "../../coordination/createWriteCoordinator";
import type { ToolsApi } from "../tools/api";
import type { CatalogTool, ManagedInstallation } from "./types";

export type CatalogRead<T> =
  | { status: "loading" }
  | { status: "ready"; value: T }
  | { status: "unavailable" }
  | { status: "error"; message: string };

interface State {
  registry: CatalogRead<CatalogTool[]>;
  inventory: CatalogRead<ManagedInstallation[]>;
  registryLatest: Record<string, string> | null;
  registryRevision: number;
  inventoryRevision: number;
}

type Message =
  | { type: "reloadRegistry" }
  | { type: "reloadInventory" }
  | { type: "registryRead"; result: CatalogRead<CatalogTool[]> }
  | { type: "registryLatestRead"; result: Record<string, string> }
  | { type: "inventoryRead"; result: CatalogRead<ManagedInstallation[]> };

function reduce(state: State, msg: Message): State {
  switch (msg.type) {
    case "reloadRegistry":
      return { ...state, registryRevision: state.registryRevision + 1 };
    case "reloadInventory":
      return { ...state, inventoryRevision: state.inventoryRevision + 1 };
    case "registryRead":
      return { ...state, registry: msg.result };
    case "registryLatestRead":
      return { ...state, registryLatest: msg.result };
    case "inventoryRead":
      return { ...state, inventory: msg.result };
  }
}

export function useCatalog(
  tools: ToolsApi,
  coordination: WriteCoordinatorFacade,
  open: boolean,
  browsing: boolean,
) {
  const [{ registry, inventory, registryLatest, registryRevision, inventoryRevision }, dispatch] =
    useReducer(reduce, {
      registry: { status: "loading" },
      inventory: { status: "loading" },
      registryLatest: null,
      registryRevision: 0,
      inventoryRevision: 0,
    });
  const reloadRegistry = useCallback(() => dispatch({ type: "reloadRegistry" }), []);
  const reloadInventory = useCallback(() => dispatch({ type: "reloadInventory" }), []);
  const latestPending = useRef(false);

  // biome-ignore lint/correctness/useExhaustiveDependencies: Reload replaces the read after retry or engine download.
  useEffect(() => {
    if (!open) return;
    let current = true;
    dispatch({ type: "registryRead", result: { status: "loading" } });
    void tools.listCatalog().then(
      (rows) => {
        if (current)
          dispatch({
            type: "registryRead",
            result: rows ? { status: "ready", value: rows } : { status: "unavailable" },
          });
      },
      (error) => {
        if (current)
          dispatch({ type: "registryRead", result: { status: "error", message: String(error) } });
      },
    );
    return () => {
      current = false;
    };
  }, [tools, open, registryRevision]);

  useEffect(() => {
    if (
      !browsing ||
      registry.status !== "ready" ||
      registryLatest !== null ||
      latestPending.current
    )
      return;
    latestPending.current = true;
    void tools
      .catalogLatest()
      .then(
        (result) => dispatch({ type: "registryLatestRead", result }),
        () => {}, // The pinned registry and version picker work independently of the index.
      )
      .finally(() => {
        latestPending.current = false;
      });
  }, [tools, browsing, registry.status, registryLatest]);

  // biome-ignore lint/correctness/useExhaustiveDependencies: Inventory writes invalidate this read.
  useEffect(() => {
    let current = true;
    void tools.otherTools().then(
      (rows) => {
        if (current)
          dispatch({
            type: "inventoryRead",
            result: rows ? { status: "ready", value: rows } : { status: "unavailable" },
          });
      },
      (error) => {
        if (current)
          dispatch({ type: "inventoryRead", result: { status: "error", message: String(error) } });
      },
    );
    return () => {
      current = false;
    };
  }, [tools, inventoryRevision]);

  useEffect(
    () =>
      coordination.subscribeInvalidation((scopes) => {
        if (scopes.includes("tools-installations")) reloadInventory();
      }),
    [coordination, reloadInventory],
  );

  return { registry, inventory, registryLatest, reloadRegistry, reloadInventory };
}
