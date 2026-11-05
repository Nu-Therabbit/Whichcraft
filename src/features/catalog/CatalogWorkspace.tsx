import { useLayoutEffect, useRef, type RefObject } from "react";
import { Button } from "../../components/ui/Button";
import { useI18n } from "../../hooks/useI18n";
import { CatalogEnginePrompt } from "./CatalogEnginePrompt";
import { CatalogVersionPicker, catalogToolName } from "./CatalogVersionPicker";
import type { CatalogTool } from "./types";
import type { useCatalog } from "./useCatalog";

export type CatalogFilter = "all" | "integrated" | "additional";

interface Props {
  catalog: ReturnType<typeof useCatalog>;
  short: string | null;
  query: string;
  setQuery: (query: string) => void;
  filter: CatalogFilter;
  setFilter: (filter: CatalogFilter) => void;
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

const FILTERS: CatalogFilter[] = ["all", "integrated", "additional"];

export function CatalogWorkspace({
  catalog,
  short,
  query,
  setQuery,
  filter,
  setFilter,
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
  const { registry, reloadRegistry, reloadInventory } = catalog;
  const scroll = useRef<HTMLDivElement>(null);
  const selected =
    registry.status === "ready" ? registry.value.find((tool) => tool.short === short) : undefined;
  const search = query.trim().toLowerCase();
  const rows =
    registry.status === "ready"
      ? registry.value.filter(
          (tool) =>
            (filter === "all" || (filter === "integrated") === Boolean(tool.integrated)) &&
            [tool.short, ...tool.aliases, catalogToolName(tool)].some((name) =>
              name.toLowerCase().includes(search),
            ),
        )
      : [];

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
        <>
          <p className="text-muted">{t("catalog.intro")}</p>
          <div className="flex flex-wrap gap-2 items-center">
            <input
              type="search"
              className="config-select max-w-72"
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              aria-label={t("catalog.search")}
              placeholder={t("catalog.search")}
            />
            <fieldset className="flex flex-wrap gap-1">
              <legend className="sr-only">{t("catalog.capability")}</legend>
              {FILTERS.map((id) => (
                <Button
                  key={id}
                  variant={filter === id ? "secondary" : "ghost"}
                  size="sm"
                  aria-pressed={filter === id}
                  onClick={() => setFilter(id)}
                >
                  {t(`catalog.filter_${id}`)}
                </Button>
              ))}
            </fieldset>
          </div>
          <p className="text-sm text-muted" role="status">
            {t("catalog.results", { count: rows.length })}
          </p>
          {rows.length ? (
            <div className="shell-panel overflow-x-auto">
              <table className="w-full text-left text-sm">
                <thead className="text-muted">
                  <tr>
                    {["tool", "description", "capability", "latest", "availability", "action"].map(
                      (column) => (
                        <th key={column} scope="col" className="px-3 py-2 font-medium">
                          {t(`catalog.${column}`)}
                        </th>
                      ),
                    )}
                  </tr>
                </thead>
                <tbody className="divide-y divide-rim-subtle">
                  {rows.map((tool) => {
                    const count = installedCount(tool);
                    const title = catalogToolName(tool);
                    return (
                      <tr key={tool.short} className="border-t border-rim-subtle">
                        <th scope="row" className="px-3 py-2 font-medium" translate="no">
                          {title}
                        </th>
                        <td className="px-3 py-2 text-muted">{tool.description}</td>
                        <td className="px-3 py-2 whitespace-nowrap">
                          {t(
                            tool.integrated
                              ? "catalog.filter_integrated"
                              : "catalog.filter_additional",
                          )}
                        </td>
                        <td className="px-3 py-2 wrap-anywhere">
                          {latest[tool.short] ??
                            t(tool.short in latest ? "catalog.no_versions" : "catalog.not_checked")}
                        </td>
                        <td className="px-3 py-2">
                          {count > 0 && <p>{t("catalog.installed_count", { count })}</p>}
                          {tool.toolRef ? (
                            <span className="text-xs text-muted" translate="no">
                              {tool.toolRef.backend}
                            </span>
                          ) : (
                            <span className="text-muted">
                              {t(`catalog.unavailable_${tool.unavailable ?? "windows"}`)}
                            </span>
                          )}
                        </td>
                        <td className="px-3 py-2">
                          <Button
                            variant="secondary"
                            size="xs"
                            data-catalog-tool={tool.short}
                            aria-label={`${t(tool.toolRef ? "catalog.versions" : "catalog.details")} · ${title}`}
                            onClick={() => {
                              browsePosition.current = {
                                top: scroll.current?.scrollTop ?? 0,
                                short: tool.short,
                              };
                              onOpen(tool.short);
                            }}
                          >
                            {t(tool.toolRef ? "catalog.versions" : "catalog.details")}
                          </Button>
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
          ) : (
            <Button
              variant="secondary"
              onClick={() => {
                setQuery("");
                setFilter("all");
              }}
            >
              {t("catalog.clear_filters")}
            </Button>
          )}
        </>
      )}
    </div>
  );
}
