import { useEffect, useState } from "react";
import { formatBytes } from "../../components/ToolsPanel/InstallSection";
import { StoreConfirm } from "../../components/ToolsPanel/StoreConfirm";
import { Button } from "../../components/ui/Button";
import { ToolLogo } from "../../components/ui/ToolLogo";
import { useAppServices } from "../../composition/AppServicesContext";
import { useWriteCoordinator } from "../../coordination/WriteCoordinatorContext";
import { useI18n } from "../../hooks/useI18n";
import { useTools } from "../tools/ToolsContext";
import { installStoreGate } from "../shell/installStoreGate";
import { TOOL_DISPLAY } from "../shell/overviewTools";
import type { CatalogTool, CatalogVersion } from "./types";

type Size = { downloadBytes: number | null; diskBytes: number | null };

function distributionLabel(distribution: string) {
  if (distribution === "cpython") return "CPython";
  if (distribution === "pypy") return "PyPy";
  return distribution[0].toUpperCase() + distribution.slice(1);
}

export function catalogToolName(tool: CatalogTool) {
  return tool.integrated ? TOOL_DISPLAY[tool.integrated].title : tool.short;
}

interface Props {
  tool: CatalogTool;
  onInstalled?: (root: string) => void;
  onView?: (root: string) => void;
  onLatest: (short: string, latest: string | null) => void;
  onBusy?: (busy: boolean) => void;
  unavailable: readonly string[];
  onUnavailable: (short: string, token: string) => void;
}

export function CatalogVersionPicker({
  tool,
  onInstalled,
  onView,
  onLatest,
  onBusy,
  unavailable,
  onUnavailable,
}: Props) {
  const { tools } = useAppServices();
  const { t } = useI18n();
  const coordination = useWriteCoordinator();
  const { state, dispatch } = useTools();
  const [distribution, setDistribution] = useState(tool.toolRef?.distribution ?? null);
  const [retry, setRetry] = useState(0);
  const [rows, setRows] = useState<CatalogVersion[] | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [filter, setFilter] = useState("");
  const [chosen, setChosen] = useState<CatalogVersion | null>(null);
  const [size, setSize] = useState<Size | null>(null);
  const [busy, setBusy] = useState(false);
  const [installError, setInstallError] = useState<string | null>(null);
  const [installedRoot, setInstalledRoot] = useState<string | null>(null);
  const store = state.settings?.installStore ?? "";
  const gate = installStoreGate(state.settings, dispatch);
  const title = catalogToolName(tool);

  // biome-ignore lint/correctness/useExhaustiveDependencies: Retry explicitly reloads the same release list.
  useEffect(() => {
    if (!tool.toolRef || !store) return;
    let current = true;
    setRows(null);
    setLoadError(null);
    void tools.catalogVersions(tool.short, distribution).then(
      (result) => {
        if (!current) return;
        const newestFirst = [...result].reverse();
        setRows(newestFirst);
        setChosen((previous) => previous ? result.find((row) => row.token === previous.token) ?? null : null);
        onLatest(
          tool.short,
          newestFirst.find(
            ({ version }) => !/(?:nightly|preview|alpha|beta|canary|[.-]rc\d*)/i.test(version),
          )?.version ?? null,
        );
      },
      (error) => {
        if (current) setLoadError(String(error));
      },
    );
    return () => {
      current = false;
    };
  }, [tools, tool, distribution, onLatest, retry, store]);

  useEffect(() => {
    if (!chosen || chosen.installedRoot) return;
    let current = true;
    void tools.catalogSize(tool.short, distribution, chosen.token).then(
      (result) => {
        if (current) setSize(result);
      },
      () => {},
    );
    return () => {
      current = false;
    };
  }, [tools, tool.short, distribution, chosen]);

  function choose(row: CatalogVersion | null) {
    setChosen(row);
    setSize(null);
    setInstallError(null);
    setInstalledRoot(null);
  }

  async function install() {
    if (!chosen || busy || !gate.confirmed) return;
    const admission = coordination.tryBeginToolsWrite("install");
    if (!admission.ok) {
      setInstallError(admission.reason);
      return;
    }
    setBusy(true);
    onBusy?.(true);
    setInstallError(null);
    let success = false;
    try {
      const result = await tools.installCatalog(tool.short, distribution, chosen.token, store);
      if (result.status === "failed") {
        if (result.reason === "windows") onUnavailable(tool.short, chosen.token);
        setInstallError(
          result.reason === "other" ? result.message : t(`catalog.failure_${result.reason}`),
        );
        return;
      }
      success = true;
      setInstalledRoot(result.root);
      setRows(
        (previous) =>
          previous?.map((row) =>
            row.token === chosen.token ? { ...row, installedRoot: result.root } : row,
          ) ?? null,
      );
      onInstalled?.(result.root);
    } catch (error) {
      setInstallError(String(error));
    } finally {
      setBusy(false);
      onBusy?.(false);
      coordination.endToolsWrite(admission.admission, success ? "success" : "failure");
    }
  }

  const selectedRoot = installedRoot ?? chosen?.installedRoot;
  const visible = rows?.filter((row) =>
    row.version.toLowerCase().includes(filter.trim().toLowerCase()),
  );
  return (
    <section className="space-y-4">
      <div className="flex items-center gap-3">
        {tool.integrated && <ToolLogo tool={tool.integrated} tile={34} size={24} />}
        <div>
          <h2 className="font-semibold text-lg" translate="no">
            {title}
          </h2>
          <p className="text-sm text-muted">{tool.description}</p>
          <p className="text-xs text-dim" translate="no">
            {tool.toolRef?.backend ?? tool.backends.join(" · ")}
          </p>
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
                onChange={(event) => {
                  choose(null);
                  setRows(null);
                  setDistribution(event.target.value);
                }}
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
            onChange={(event) => setFilter(event.target.value)}
            aria-label={t("tools.install.filter")}
            placeholder={t("tools.install.filter")}
          />
          {loadError ? (
            <div className="space-y-2">
              <p role="alert" className="text-danger wrap-anywhere">
                {loadError}
              </p>
              <Button variant="secondary" onClick={() => setRetry((revision) => revision + 1)}>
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
                    className={`w-full min-h-12 rounded-control border p-2 text-left break-all hover:bg-hover focus-visible:ring-2 focus-visible:ring-accent ${chosen?.token === row.token ? "border-accent bg-selection" : "border-rim-subtle"}`}
                    onClick={() => choose(row)}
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
                  {state.settings && !gate.confirmed && (
                    <StoreConfirm
                      installStore={gate.installStore}
                      busy={busy || state.savingSettings}
                      onConfirmStore={gate.onConfirm}
                    />
                  )}
                  {!gate.confirmed && state.error && (
                    <p role="alert" className="text-danger">
                      {state.error}
                    </p>
                  )}
                  <Button
                    variant="primary"
                    disabled={busy || !gate.confirmed || unavailable.includes(chosen.token)}
                    onClick={() => void install()}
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
