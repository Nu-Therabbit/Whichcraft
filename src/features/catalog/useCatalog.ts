import { useCallback, useEffect, useReducer } from "react";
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
  registryRevision: number;
  inventoryRevision: number;
}

type Message =
  | { type: "reloadRegistry" }
  | { type: "reloadInventory" }
  | { type: "registryRead"; result: CatalogRead<CatalogTool[]> }
  | { type: "inventoryRead"; result: CatalogRead<ManagedInstallation[]> };

function reduce(state: State, msg: Message): State {
  switch (msg.type) {
    case "reloadRegistry":
      return { ...state, registryRevision: state.registryRevision + 1 };
    case "reloadInventory":
      return { ...state, inventoryRevision: state.inventoryRevision + 1 };
    case "registryRead":
      return { ...state, registry: msg.result };
    case "inventoryRead":
      return { ...state, inventory: msg.result };
  }
}

export function useCatalog(tools: ToolsApi, coordination: WriteCoordinatorFacade, open: boolean) {
  const [{ registry, inventory, registryRevision, inventoryRevision }, dispatch] = useReducer(
    reduce,
    {
      registry: { status: "loading" },
      inventory: { status: "loading" },
      registryRevision: 0,
      inventoryRevision: 0,
    },
  );
  const reloadRegistry = useCallback(() => dispatch({ type: "reloadRegistry" }), []);
  const reloadInventory = useCallback(() => dispatch({ type: "reloadInventory" }), []);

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

  return { registry, inventory, reloadRegistry, reloadInventory };
}
