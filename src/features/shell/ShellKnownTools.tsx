import { Button } from "../../components/ui/Button";
import { useI18n } from "../../hooks/useI18n";
import type { VersionNotReadReason, VersionRead } from "../tools/types";
import type { KnownToolsSlice } from "./toolsOverviewReduce";
import { useKnownToolActions } from "./useKnownToolActions";

const NOT_READ_TEXT = {
  unsupported: "desktop_shell.known_version_unsupported",
  notExe: "desktop_shell.known_version_not_exe",
  windowsApps: "desktop_shell.known_version_windows_apps",
  downloads: "desktop_shell.known_version_downloads",
  failed: "desktop_shell.known_version_failed",
} as const satisfies Record<VersionNotReadReason, string>;

function CopyVersionText({ path, versions }: { path: string; versions: KnownToolsSlice["versions"] }) {
  const { t } = useI18n();
  if (!versions) return <span className="text-xs text-muted">{t("desktop_shell.known_version_reading")}</span>;
  const read: VersionRead = versions[path] ?? { status: "notRead", reason: "failed" };
  return read.status === "read" ? (
    <span className="font-mono text-xs" translate="no">
      {read.version}
    </span>
  ) : (
    <span className="text-xs text-muted">{t(NOT_READ_TEXT[read.reason])}</span>
  );
}

/** The known tools a new process finds on PATH: a plain list, so it does not look switchable. */
export function ShellKnownTools({ known: { tools, loading, error, versions }, onRetry }: { known: KnownToolsSlice; onRetry: () => void }) {
  const { t } = useI18n();
  const { notice, send } = useKnownToolActions();

  return (
    <section aria-labelledby="known-tools-heading" className="mt-5 space-y-2">
      <h2 id="known-tools-heading" className="shell-section-title">
        {t("desktop_shell.known_tools")}
      </h2>
      <p className="text-xs text-muted">{t("desktop_shell.known_tools_hint")}</p>
      {notice?.kind === "copied" && (
        <p role="status" className="text-sm text-success">
          {t("desktop_shell.known_path_copied", { name: notice.name })}
        </p>
      )}
      {notice?.kind === "error" && (
        <p role="alert" className="text-sm text-danger wrap-anywhere">
          {notice.message}
        </p>
      )}
      {error ? (
        <div className="space-y-2">
          <p role="alert" className="text-danger wrap-anywhere">
            {error}
          </p>
          <Button variant="secondary" size="sm" onClick={onRetry}>
            {t("desktop_shell.retry_scan")}
          </Button>
        </div>
      ) : tools.length > 0 ? (
        <ul className="shell-panel">
          {tools.map((tool) => (
            <li key={tool.id} className="shell-panel-row flex flex-wrap items-center gap-2 px-3 py-2">
              <div className="min-w-0 flex-1 basis-64">
                <p className="flex flex-wrap items-baseline gap-x-2">
                  <span className="font-medium" translate="no">
                    {tool.name}
                  </span>
                  <CopyVersionText path={tool.effective.path} versions={versions} />
                </p>
                <p className="font-mono text-xs wrap-anywhere" translate="no">
                  {tool.effective.path}
                </p>
                {tool.effective.target && (
                  <p className="text-xs text-muted wrap-anywhere">{t("desktop_shell.known_link", { path: tool.effective.target })}</p>
                )}
                {tool.shadowed.map((copy) => (
                  <p key={copy.path} className="mt-1 text-xs text-muted wrap-anywhere">
                    <span className="shell-pill shell-pill-warn mr-1.5">{t("check_command.shadowed")}</span>
                    <span className="font-mono" translate="no">
                      {copy.path}
                    </span>{" "}
                    <CopyVersionText path={copy.path} versions={versions} />
                  </p>
                ))}
              </div>
              <Button variant="secondary" size="xs" aria-label={`${t("tools.uninstall.open_folder")}: ${tool.name}`} onClick={() => void send({ type: "openFolder", tool })}>
                {t("tools.uninstall.open_folder")}
              </Button>
              <Button variant="secondary" size="xs" aria-label={`${t("desktop_shell.known_copy_path")}: ${tool.name}`} onClick={() => void send({ type: "copyPath", tool })}>
                {t("desktop_shell.known_copy_path")}
              </Button>
            </li>
          ))}
        </ul>
      ) : (
        <p className="text-sm text-muted">{t(loading ? "desktop_shell.loading" : "desktop_shell.known_tools_empty")}</p>
      )}
    </section>
  );
}
