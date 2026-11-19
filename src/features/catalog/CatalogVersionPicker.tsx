import { formatBytes } from "../../components/ToolsPanel/InstallSection";
import { StoreConfirm } from "../../components/ToolsPanel/StoreConfirm";
import { Button } from "../../components/ui/Button";
import { useI18n } from "../../hooks/useI18n";
import { TOOL_DISPLAY } from "../shell/overviewTools";
import { catalogTags } from "./catalogTags";
import { CatalogToolIcon } from "./CatalogToolIcon";
import type { CatalogTool } from "./types";
import { useVersionPicker, type VersionPickerEvents } from "./useVersionPicker";

function distributionLabel(distribution: string) {
  if (distribution === "cpython") return "CPython";
  if (distribution === "pypy") return "PyPy";
  return distribution[0].toUpperCase() + distribution.slice(1);
}

export function catalogToolName(tool: CatalogTool) {
  return tool.integrated ? TOOL_DISPLAY[tool.integrated].title : tool.short;
}

interface Props extends VersionPickerEvents {
  tool: CatalogTool;
  onView?: (root: string) => void;
  unavailable: readonly string[];
}

export function CatalogVersionPicker({ tool, onView, unavailable, ...events }: Props) {
  const { t } = useI18n();
  const { state, send, gate, store, settings, savingSettings, settingsError } = useVersionPicker(
    tool,
    events,
  );
  const { distribution, rows, loadError, filter, chosen, size, busy, failure } = state;
  const installError =
    failure &&
    (failure.reason === "other" ? failure.message : t(`catalog.failure_${failure.reason}`));
  const title = catalogToolName(tool);
  const tags = catalogTags(tool.short);
  const selectedRoot = chosen?.installedRoot;
  const visible = rows?.filter((row) =>
    row.version.toLowerCase().includes(filter.trim().toLowerCase()),
  );
  return (
    <section className="space-y-4">
      <div className="flex items-center gap-3">
        <CatalogToolIcon tool={tool} />
        <div>
          <h2 className="font-semibold text-lg" translate="no">
            {title}
          </h2>
          <p className="text-sm text-muted">{tool.description}</p>
          <p className="text-xs text-dim" translate="no">
            {tool.toolRef?.backend ?? tool.backends.join(" · ")}
          </p>
          {tags && (
            <p className="text-xs text-muted">
              {[...tags.ecosystems, ...tags.types.map((type) => t(`catalog.type_${type}`))].join(
                " · ",
              )}
            </p>
          )}
        </div>
      </div>
      {!tool.toolRef ? (
        <p>{t(`catalog.unavailable_${tool.unavailable ?? "windows"}`)}</p>
      ) : (
        <>
          {tool.distributions.length > 1 && (
            <label className="block text-sm">
              {t("catalog.distribution")}
              <select
                className="config-select mt-1"
                value={distribution ?? ""}
                disabled={busy}
                onChange={(event) =>
                  send({ type: "chooseDistribution", distribution: event.target.value })
                }
              >
                {tool.distributions.map((id) => (
                  <option key={id} value={id}>
                    {distributionLabel(id)}
                  </option>
                ))}
              </select>
            </label>
          )}
          <input
            type="search"
            className="config-select"
            value={filter}
            onChange={(event) => send({ type: "filter", filter: event.target.value })}
            aria-label={t("tools.install.filter")}
            placeholder={t("tools.install.filter")}
          />
          {loadError ? (
            <div className="space-y-2">
              <p role="alert" className="text-danger wrap-anywhere">
                {loadError}
              </p>
              <Button variant="secondary" onClick={() => send({ type: "retry" })}>
                {t("catalog.retry")}
              </Button>
            </div>
          ) : !visible ? (
            <p role="status">{t("app.loading")}</p>
          ) : visible.length === 0 ? (
            <p className="text-muted">{t("catalog.no_versions")}</p>
          ) : (
            <ul
              className="grid grid-cols-[repeat(auto-fit,minmax(9rem,1fr))] gap-2 max-h-64 overflow-auto p-1"
              aria-label={t("catalog.versions")}
            >
              {visible.map((row) => (
                <li key={row.token}>
                  <button
                    type="button"
                    aria-pressed={chosen?.token === row.token}
                    disabled={busy}
                    className="accent-hover accent-selection [--selection-border:var(--color-rim-subtle)] w-full min-h-12 rounded-control p-2 text-left break-all transition-colors focus-visible:ring-2 focus-visible:ring-accent"
                    onClick={() => send({ type: "chooseRelease", release: row })}
                  >
                    <span className="font-mono" translate="no">
                      {row.version}
                    </span>
                    {row.installedRoot && (
                      <span className="block text-xs text-muted">{t("catalog.installed")}</span>
                    )}
                    {unavailable.includes(row.token) && (
                      <span className="block text-xs text-warn">
                        {t("catalog.failure_windows")}
                      </span>
                    )}
                  </button>
                </li>
              ))}
            </ul>
          )}
          {chosen && rows && (
            <section className="shell-panel space-y-2 p-3 text-sm">
              <h3 className="font-semibold">{t("catalog.summary")}</h3>
              <p translate="no">
                {title}
                {distribution && ` · ${distributionLabel(distribution)}`} · {chosen.version}
              </p>
              <p className="text-muted wrap-anywhere">{t("tools.install.into", { store })}</p>
              <p className="text-muted">
                {size?.downloadBytes != null
                  ? t("tools.install.size", { size: formatBytes(size.downloadBytes) })
                  : t("tools.install.size_unknown")}
                {size?.diskBytes != null &&
                  ` ${t("tools.install.disk", { size: formatBytes(size.diskBytes) })}`}
              </p>
              {installError && (
                <p role="alert" className="text-danger wrap-anywhere">
                  {installError}
                </p>
              )}
              {selectedRoot ? (
                <>
                  <p role="status">{t("catalog.installed")}</p>
                  {onView ? (
                    <Button variant="secondary" onClick={() => onView(selectedRoot)}>
                      {t("catalog.view_installation")}
                    </Button>
                  ) : (
                    <p className="text-muted wrap-anywhere">{selectedRoot}</p>
                  )}
                </>
              ) : (
                <>
                  {settings && !gate.confirmed && (
                    <StoreConfirm
                      installStore={gate.installStore}
                      busy={busy || savingSettings}
                      onConfirmStore={gate.onConfirm}
                    />
                  )}
                  {!gate.confirmed && settingsError && (
                    <p role="alert" className="text-danger">
                      {settingsError}
                    </p>
                  )}
                  <Button
                    variant="primary"
                    disabled={busy || !gate.confirmed || unavailable.includes(chosen.token)}
                    onClick={() => send({ type: "install" })}
                  >
                    {t(
                      busy
                        ? "tools.install.installing"
                        : installError
                          ? "catalog.retry"
                          : "tools.install.install",
                    )}
                  </Button>
                </>
              )}
            </section>
          )}
        </>
      )}
    </section>
  );
}
