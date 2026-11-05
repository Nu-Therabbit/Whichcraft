import { useEffect, useState } from "react";
import { formatBytes } from "../../components/ToolsPanel/InstallSection";
import { Button } from "../../components/ui/Button";
import { useAppServices } from "../../composition/AppServicesContext";
import { useI18n } from "../../hooks/useI18n";
import type { MiseStatus } from "../tools/types";

export function CatalogEnginePrompt({ onReady }: { onReady: () => void }) {
  const { tools } = useAppServices();
  const { t } = useI18n();
  const [status, setStatus] = useState<MiseStatus | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let current = true;
    void tools.getMiseStatus().then(
      (status) => {
        if (current) setStatus(status);
      },
      () => {},
    );
    return () => {
      current = false;
    };
  }, [tools]);

  async function download() {
    setBusy(true);
    setError(null);
    try {
      await tools.downloadCatalogEngine();
      onReady();
    } catch (error) {
      setError(String(error));
    } finally {
      setBusy(false);
    }
  }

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
