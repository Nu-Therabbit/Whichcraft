import { useCallback, useEffect, useState } from "react";
import type { WriteCoordinatorFacade } from "../../coordination/createWriteCoordinator";
import type { ToolsApi } from "../tools/api";
import type { CatalogTool, ManagedInstallation } from "./types";

export type CatalogRead<T> =
  | { status: "loading" }
  | { status: "ready"; value: T }
  | { status: "unavailable" }
  | { status: "error"; message: string };

export function useCatalog(tools: ToolsApi, coordination: WriteCoordinatorFacade, open: boolean) {
  const [registry, setRegistry] = useState<CatalogRead<CatalogTool[]>>({ status: "loading" });
  const [inventory, setInventory] = useState<CatalogRead<ManagedInstallation[]>>({
    status: "loading",
  });
  const [registryRevision, setRegistryRevision] = useState(0);
  const [inventoryRevision, setInventoryRevision] = useState(0);
  const reloadRegistry = useCallback(() => setRegistryRevision((revision) => revision + 1), []);
  const reloadInventory = useCallback(() => setInventoryRevision((revision) => revision + 1), []);

  // biome-ignore lint/correctness/useExhaustiveDependencies: Reload replaces the read after retry or engine download.
  useEffect(() => {
    if (!open) return;
    let current = true;
    setRegistry({ status: "loading" });
    void tools.listCatalog().then(
      (rows) => {
        if (current)
          setRegistry(rows ? { status: "ready", value: rows } : { status: "unavailable" });
      },
      (error) => {
        if (current) setRegistry({ status: "error", message: String(error) });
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
          setInventory(rows ? { status: "ready", value: rows } : { status: "unavailable" });
      },
      (error) => {
        if (current) setInventory({ status: "error", message: String(error) });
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
