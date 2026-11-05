import { useEffect, useReducer } from "react";
import { formatBytes } from "../../components/ToolsPanel/InstallSection";
import { Button } from "../../components/ui/Button";
import { useAppServices } from "../../composition/AppServicesContext";
import { useI18n } from "../../hooks/useI18n";
import type { MiseStatus } from "../tools/types";

type EngineState = { status: MiseStatus | null; busy: boolean; error: string | null };
type EngineEvent =
  | { type: "status"; status: MiseStatus }
  | { type: "downloading" }
  | { type: "failed"; error: string }
  | { type: "ready" };

function reduce(state: EngineState, event: EngineEvent): EngineState {
  switch (event.type) {
    case "status":
      return { ...state, status: event.status };
    case "downloading":
      return { ...state, busy: true, error: null };
    case "failed":
      return { ...state, busy: false, error: event.error };
    case "ready":
      return { ...state, busy: false };
  }
}

function useEngineDownload(onReady: () => void) {
  const { tools } = useAppServices();
  const [state, dispatch] = useReducer(reduce, { status: null, busy: false, error: null });

  useEffect(() => {
    let current = true;
    void tools.getMiseStatus().then(
      (status) => {
        if (current) dispatch({ type: "status", status });
      },
      () => {},
    );
    return () => {
      current = false;
    };
  }, [tools]);

  async function download() {
    if (state.busy) return;
    dispatch({ type: "downloading" });
    try {
      await tools.downloadCatalogEngine();
      dispatch({ type: "ready" });
      onReady();
    } catch (error) {
      dispatch({ type: "failed", error: String(error) });
    }
  }

  return { state, download };
}

export function CatalogEnginePrompt({ onReady }: { onReady: () => void }) {
  const { t } = useI18n();
  const {
    state: { status, busy, error },
    download,
  } = useEngineDownload(onReady);

  return (
    <section className="shell-panel p-4 space-y-3">
      <p>{t("catalog.engine_required")}</p>
      {status && (
        <p className="text-muted text-sm">
          {t("tools.install.mise_first", {
            version: status.version,
            size: formatBytes(status.downloadBytes),
          })}
        </p>
      )}
      {error && (
        <p role="alert" className="text-danger wrap-anywhere">
          {error}
        </p>
      )}
      <Button variant="primary" disabled={busy} onClick={() => void download()}>
        {t(busy ? "catalog.downloading" : error ? "catalog.retry" : "catalog.download")}
      </Button>
    </section>
  );
}
