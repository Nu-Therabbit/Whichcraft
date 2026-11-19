import { Button } from "../../components/ui/Button";
import { useI18n } from "../../hooks/useI18n";
import { catalogTags } from "./catalogTags";
import { CatalogToolIcon } from "./CatalogToolIcon";
import { catalogToolName } from "./CatalogVersionPicker";
import type { CatalogTool } from "./types";

const SCOPES = ["installable", "installed", "all"] as const;
const PAGE_SIZE = 9;

export interface CatalogBrowse {
  scope: (typeof SCOPES)[number];
  query: string;
  backend: string;
  ecosystem: string;
  type: string;
  page: number;
}

export const INITIAL_CATALOG_BROWSE: CatalogBrowse = {
  scope: "installable",
  query: "",
  backend: "",
  ecosystem: "",
  type: "",
  page: 0,
};

interface Props {
  tools: CatalogTool[];
  browse: CatalogBrowse;
  onBrowse: (browse: CatalogBrowse) => void;
  onOpen: (short: string) => void;
  installedCount: (tool: CatalogTool) => number;
  latest: Record<string, string | null>;
  registryLatest: Record<string, string> | null;
}

function FilterSelect({
  label,
  placeholder,
  value,
  options,
  onChange,
}: {
  label: string;
  placeholder: string;
  value: string;
  options: { id: string; name: string }[];
  onChange: (value: string) => void;
}) {
  return (
    <label className="flex flex-col gap-1 text-xs text-muted">
      {label}
      <select
        className="config-select"
        value={value}
        onChange={(event) => onChange(event.target.value)}
      >
        <option value="">{placeholder}</option>
        {options.map(({ id, name }) => (
          <option key={id} value={id}>
            {name}
          </option>
        ))}
      </select>
    </label>
  );
}

function sortedValues(values: string[]) {
  return [...new Set(values)].sort((a, b) => a.localeCompare(b));
}

export function CatalogBrowser({
  tools,
  browse,
  onBrowse,
  onOpen,
  installedCount,
  latest,
  registryLatest,
}: Props) {
  const { t } = useI18n();
  const { scope, query, backend, ecosystem, type } = browse;
  const search = query.trim().toLowerCase();
  const entries = tools.map((tool) => ({
    tool,
    name: catalogToolName(tool),
    backends: [...new Set(tool.backends.map((value) => value.split(":", 1)[0]))],
    tags: catalogTags(tool.short),
    count: installedCount(tool),
  }));
  const matching = entries.filter(
    (entry) =>
      (scope !== "installable" || entry.tool.toolRef !== null) &&
      (scope !== "installed" || entry.count > 0) &&
      (!ecosystem || entry.tags?.ecosystems.includes(ecosystem)) &&
      (!type || entry.tags?.types.includes(type)) &&
      [entry.name, entry.tool.short, entry.tool.description, ...entry.tool.aliases].some((value) =>
        value.toLowerCase().includes(search),
      ),
  );
  const backendCounts = new Map<string, number>();
  for (const entry of matching) {
    for (const family of entry.backends)
      backendCounts.set(family, (backendCounts.get(family) ?? 0) + 1);
  }
  const options = {
    backend: sortedValues(entries.flatMap((entry) => entry.backends)).map((id) => ({
      id,
      name: `${id} (${backendCounts.get(id) ?? 0})`,
    })),
    ecosystem: sortedValues(entries.flatMap((entry) => entry.tags?.ecosystems ?? [])).map((id) => ({
      id,
      name: id,
    })),
    type: sortedValues(entries.flatMap((entry) => entry.tags?.types ?? []))
      .map((id) => ({ id, name: t(`catalog.type_${id}`) }))
      .sort((a, b) => a.name.localeCompare(b.name)),
  };
  const rows = backend ? matching.filter((entry) => entry.backends.includes(backend)) : matching;
  const pageCount = Math.ceil(rows.length / PAGE_SIZE);
  const page = Math.min(browse.page, Math.max(0, pageCount - 1));
  const start = page * PAGE_SIZE;
  const end = Math.min(start + PAGE_SIZE, rows.length);

  return (
    <>
      <p className="text-muted">{t("catalog.intro")}</p>
      <div className="space-y-3">
        <div className="flex flex-wrap items-end gap-2">
          <label className="flex max-w-72 min-w-40 flex-1 flex-col gap-1 text-xs text-muted">
            {t("catalog.search_label")}
            <input
              type="search"
              className="config-select"
              value={query}
              onChange={(event) => onBrowse({ ...browse, query: event.target.value, page: 0 })}
              placeholder={t("catalog.search")}
            />
          </label>
          <fieldset className="flex flex-wrap gap-1 rounded-control border border-rim-subtle p-0.5">
            <legend className="sr-only">{t("catalog.scope")}</legend>
            {SCOPES.map((id) => (
              <Button
                key={id}
                variant="ghost"
                size="sm"
                className="accent-selection"
                aria-pressed={scope === id}
                onClick={() => onBrowse({ ...browse, scope: id, page: 0 })}
              >
                {t(`catalog.filter_${id}`)}
              </Button>
            ))}
          </fieldset>
        </div>
        <fieldset className="flex flex-wrap gap-2">
          <legend className="sr-only">{t("catalog.filters")}</legend>
          {(["backend", "ecosystem", "type"] as const).map((facet) => (
            <FilterSelect
              key={facet}
              label={t(`catalog.${facet}`)}
              placeholder={t(`catalog.any_${facet}`)}
              value={browse[facet]}
              options={options[facet]}
              onChange={(value) => onBrowse({ ...browse, [facet]: value, page: 0 })}
            />
          ))}
        </fieldset>
      </div>
      <div className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1 text-sm text-muted">
        <div>
          <p role="status">{t("catalog.results", { count: rows.length })}</p>
          {scope === "all" && (ecosystem || type) && (
            <p className="text-xs">
              {t("catalog.tag_coverage", { count: entries.filter((entry) => entry.tags).length })}
            </p>
          )}
        </div>
        {registryLatest !== null && <p className="text-xs">{t("catalog.latest_source")}</p>}
      </div>
      {rows.length > 0 ? (
        <div className="shell-panel overflow-x-auto">
          <table className="w-full text-left text-sm">
            <thead className="text-muted">
              <tr>
                {(["tool", "backend", "latest", "availability", "action"] as const).map(
                  (column) => (
                    <th key={column} scope="col" className="px-3 py-2 font-medium">
                      {t(`catalog.${column}`)}
                    </th>
                  ),
                )}
              </tr>
            </thead>
            <tbody className="divide-y divide-rim-subtle">
              {rows.slice(start, end).map(({ tool, name, backends, count }) => {
                const action = t(tool.toolRef ? "catalog.versions" : "catalog.details");
                const version = Object.prototype.hasOwnProperty.call(latest, tool.short)
                  ? (latest[tool.short] ?? t("catalog.no_versions"))
                  : registryLatest &&
                      Object.prototype.hasOwnProperty.call(registryLatest, tool.short)
                    ? registryLatest[tool.short]
                    : t("catalog.not_checked");
                return (
                  <tr key={tool.short} className="border-t border-rim-subtle">
                    <th scope="row" className="min-w-28 px-3 py-2 font-medium">
                      <div className="flex items-center gap-2">
                        <CatalogToolIcon tool={tool} compact />
                        <div className="min-w-0">
                          <span className="wrap-anywhere" translate="no">
                            {name}
                          </span>
                          {ecosystem || type ? (
                            <span className="block text-xs font-normal text-muted wrap-anywhere">
                              {[ecosystem, type && t(`catalog.type_${type}`)]
                                .filter(Boolean)
                                .join(" · ")}
                            </span>
                          ) : (
                            <span className="block max-w-48 truncate text-xs font-normal text-muted">
                              {tool.description}
                            </span>
                          )}
                        </div>
                      </div>
                    </th>
                    <td className="px-3 py-2" translate="no">
                      <div className="flex flex-wrap gap-1">
                        {backends.map((name) => (
                          <span
                            key={name}
                            className="rounded-control bg-field px-1.5 py-0.5 text-xs text-muted"
                          >
                            {name}
                          </span>
                        ))}
                      </div>
                    </td>
                    <td className="px-3 py-2 tabular-nums wrap-anywhere">{version}</td>
                    <td className="px-3 py-2">
                      {count > 0 && (
                        <p className="text-success">{t("catalog.installed_count", { count })}</p>
                      )}
                      {tool.integrated && (
                        <span className="block text-xs text-muted">{t("catalog.integrated")}</span>
                      )}
                      {tool.toolRef ? (
                        <>
                          {count === 0 && (
                            <span className="text-success">{t("catalog.filter_installable")}</span>
                          )}
                          {backends.length > 1 && (
                            <span className="block text-xs text-muted" translate="no">
                              {tool.toolRef.backend}
                            </span>
                          )}
                        </>
                      ) : (
                        <span className="text-muted">
                          {t(`catalog.unavailable_${tool.unavailable ?? "windows"}`)}
                        </span>
                      )}
                    </td>
                    <td className="px-3 py-2 text-right">
                      <Button
                        variant="secondary"
                        size="xs"
                        data-catalog-tool={tool.short}
                        aria-label={`${action} · ${name}`}
                        onClick={() => onOpen(tool.short)}
                      >
                        {action}
                      </Button>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      ) : (
        <div className="space-y-2">
          <p className="text-sm text-muted">{t("catalog.no_tools")}</p>
          <Button
            variant="secondary"
            onClick={() => onBrowse({ ...INITIAL_CATALOG_BROWSE, scope: "all" })}
          >
            {t("catalog.clear_filters")}
          </Button>
        </div>
      )}
      {pageCount > 1 && (
        <div className="flex flex-wrap items-center justify-between gap-2 text-sm text-muted">
          <span role="status">
            {t("catalog.page_range", { start: start + 1, end, total: rows.length })}
          </span>
          <div className="flex gap-2">
            <Button
              variant="secondary"
              size="sm"
              disabled={page === 0}
              onClick={() => onBrowse({ ...browse, page: page - 1 })}
            >
              {t("catalog.previous_page")}
            </Button>
            <Button
              variant="secondary"
              size="sm"
              disabled={page === pageCount - 1}
              onClick={() => onBrowse({ ...browse, page: page + 1 })}
            >
              {t("catalog.next_page")}
            </Button>
          </div>
        </div>
      )}
    </>
  );
}
