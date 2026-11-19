import { useLayoutEffect, useRef, type RefObject } from "react";
import { Button } from "../../components/ui/Button";
import { useI18n } from "../../hooks/useI18n";
import { CatalogBrowser, type CatalogBrowse } from "./CatalogBrowser";
import { CatalogEnginePrompt } from "./CatalogEnginePrompt";
import { CatalogVersionPicker } from "./CatalogVersionPicker";
import type { CatalogTool } from "./types";
import type { useCatalog } from "./useCatalog";

interface Props {
  catalog: ReturnType<typeof useCatalog>;
  short: string | null;
  browse: CatalogBrowse;
  onBrowse: (browse: CatalogBrowse) => void;
  browsePosition: RefObject<{ top: number; short: string | null }>;
  latest: Record<string, string | null>;
  onLatest: (short: string, latest: string | null) => void;
  installedCount: (tool: CatalogTool) => number;
  onOpen: (short: string) => void;
  onBack: () => void;
  onView: (tool: CatalogTool, root: string) => void;
  onBusy: (busy: boolean) => void;
  unavailable: Record<string, string[]>;
  onUnavailable: (short: string, token: string) => void;
}

export function CatalogWorkspace({
  catalog,
  short,
  browse,
  onBrowse,
  browsePosition,
  latest,
  onLatest,
  installedCount,
  onOpen,
  onBack,
  onView,
  onBusy,
  unavailable,
  onUnavailable,
}: Props) {
  const { t } = useI18n();
  const { registry, registryLatest, reloadRegistry, reloadInventory } = catalog;
  const scroll = useRef<HTMLDivElement>(null);
  const selected =
    registry.status === "ready" ? registry.value.find((tool) => tool.short === short) : undefined;

  useLayoutEffect(() => {
    const workspace = scroll.current;
    if (!workspace) return;
    if (short) {
      workspace.scrollTop = 0;
      workspace.querySelector<HTMLElement>("[data-catalog-back]")?.focus({ preventScroll: true });
      return;
    }
    if (registry.status !== "ready") return;
    workspace.scrollTop = browsePosition.current.top;
    const trigger = Array.from(
      workspace.querySelectorAll<HTMLButtonElement>("[data-catalog-tool]"),
    ).find((button) => button.dataset.catalogTool === browsePosition.current.short);
    trigger?.focus({ preventScroll: true });
    browsePosition.current.short = null;
  }, [short, browsePosition, registry.status]);

  return (
    <div
      ref={scroll}
      className="shell-scroll space-y-4 pt-4"
      onScroll={(event) => {
        if (!short) browsePosition.current.top = event.currentTarget.scrollTop;
      }}
    >
      {short && (
        <Button variant="ghost" data-catalog-back onClick={onBack}>
          {t("catalog.back")}
        </Button>
      )}
      {registry.status === "loading" && <p role="status">{t("app.loading")}</p>}
      {registry.status === "error" && (
        <div className="space-y-2">
          <p role="alert" className="text-danger wrap-anywhere">
            {registry.message}
          </p>
          <Button variant="secondary" onClick={reloadRegistry}>
            {t("catalog.retry")}
          </Button>
        </div>
      )}
      {registry.status === "unavailable" && (
        <CatalogEnginePrompt
          onReady={() => {
            reloadRegistry();
            reloadInventory();
          }}
        />
      )}
      {short &&
        registry.status === "ready" &&
        (selected ? (
          <CatalogVersionPicker
            key={selected.short}
            tool={selected}
            onLatest={onLatest}
            onBusy={onBusy}
            unavailable={unavailable[selected.short] ?? []}
            onUnavailable={onUnavailable}
            onView={(root) => onView(selected, root)}
          />
        ) : (
          <p role="alert">{t("catalog.tool_not_found")}</p>
        ))}
      {!short && registry.status === "ready" && (
        <CatalogBrowser
          tools={registry.value}
          browse={browse}
          onBrowse={onBrowse}
          latest={latest}
          registryLatest={registryLatest}
          installedCount={installedCount}
          onOpen={(tool) => {
            browsePosition.current = { top: scroll.current?.scrollTop ?? 0, short: tool };
            onOpen(tool);
          }}
        />
      )}
    </div>
  );
}
