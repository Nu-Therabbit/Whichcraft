import { Button } from "../../components/ui/Button";
import { useI18n } from "../../hooks/useI18n";
import type { ManagedBy, VersionDetails, VersionNotReadReason, VersionRead } from "../tools/types";
import type { KnownToolsSlice } from "./toolsOverviewReduce";
import { useKnownToolActions } from "./useKnownToolActions";

const NOT_READ_TEXT = {
  notExe: "desktop_shell.known_version_not_exe",
  windowsApps: "desktop_shell.known_version_windows_apps",
  downloads: "desktop_shell.known_version_downloads",
  noSdk: "desktop_shell.known_version_no_sdk",
  noDefaultToolchain: "desktop_shell.known_version_no_default",
  toolchainMissing: "desktop_shell.known_version_toolchain_missing",
  defaultUnknown: "desktop_shell.known_version_default_unknown",
  failed: "desktop_shell.known_version_failed",
} as const satisfies Record<VersionNotReadReason, string>;

function VersionText({ read }: { read: VersionRead }) {
  const { t } = useI18n();
  return read.status === "read" ? (
    <span className="font-mono text-xs" translate="no">
      {read.version}
    </span>
  ) : (
    <span className="text-xs text-muted">{t(NOT_READ_TEXT[read.reason])}</span>
  );
}

function CopyVersionText({
  path,
  versions,
}: {
  path: string;
  versions: KnownToolsSlice["versions"];
}) {
  const { t } = useI18n();
  if (!versions)
    return <span className="text-xs text-muted">{t("desktop_shell.known_version_reading")}</span>;
  return <VersionText read={versions[path]?.version ?? { status: "notRead", reason: "failed" }} />;
}

/** Names of programs, which are never translated. */
const MANAGER_NAME = {
  whichcraft: "Whichcraft",
  rustup: "rustup",
  scoop: "Scoop",
  chocolatey: "Chocolatey",
  winget: "winget",
} as const;

function managerText(manager: ManagedBy | null | undefined, t: ReturnType<typeof useI18n>["t"]) {
  if (!manager) return t("desktop_shell.known_manager_unknown");
  switch (manager.kind) {
    case "program":
      return t("desktop_shell.known_manager_program", { name: manager.name });
    case "dotnetInstaller":
      return t("desktop_shell.known_manager_dotnet");
    default:
      return t("desktop_shell.known_managed_by", { name: MANAGER_NAME[manager.kind] });
  }
}

function ManagerText({ path, managers }: { path: string; managers: KnownToolsSlice["managers"] }) {
  const { t } = useI18n();
  if (!managers) return null;
  return <span className="text-xs text-muted">{managerText(managers[path], t)}</span>;
}

/** The versions a command picks between, and what can make a project get another one. */
function Details({ details }: { details: VersionDetails | null | undefined }) {
  const { t } = useI18n();
  if (!details) return null;
  if (details.kind === "dotnetSdks") {
    return (
      <div className="mt-1 text-xs text-muted">
        <ul
          aria-label={t("desktop_shell.known_sdks")}
          className="flex flex-wrap gap-x-3 font-mono"
          translate="no"
        >
          {details.sdks.map((sdk) => (
            <li key={`${sdk.path} ${sdk.version}`}>{sdk.version}</li>
          ))}
        </ul>
        <p>{t("desktop_shell.known_sdk_hint")}</p>
      </div>
    );
  }
  return (
    <div className="mt-1 text-xs text-muted">
      {details.overriddenBy && (
        <p className="text-fg wrap-anywhere">
          {t("desktop_shell.known_toolchain_override", { name: details.overriddenBy })}
        </p>
      )}
      <ul aria-label={t("desktop_shell.known_toolchains")}>
        {details.toolchains.map((toolchain) => (
          <li key={toolchain.name} className="flex flex-wrap items-baseline gap-x-2 wrap-anywhere">
            <span className="font-mono" translate="no">
              {toolchain.name}
            </span>
            <VersionText read={toolchain.version} />
            {toolchain.default && (
              <span className="shell-pill">{t("desktop_shell.known_toolchain_default")}</span>
            )}
          </li>
        ))}
      </ul>
      <p>{t("desktop_shell.known_toolchain_hint")}</p>
    </div>
  );
}

/** The known tools a new process finds on PATH: a plain list, so it does not look switchable. */
export function ShellKnownTools({
  known: { tools, loading, error, versions, managers },
  onRetry,
}: {
  known: KnownToolsSlice;
  onRetry: () => void;
}) {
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
            <li
              key={tool.id}
              className="shell-panel-row flex flex-wrap items-center gap-2 px-3 py-2"
            >
              <div className="min-w-0 flex-1 basis-64">
                <p className="flex flex-wrap items-baseline gap-x-2">
                  <span className="font-medium" translate="no">
                    {tool.name}
                  </span>
                  <CopyVersionText path={tool.effective.path} versions={versions} />
                  <ManagerText path={tool.effective.path} managers={managers} />
                </p>
                <p className="font-mono text-xs wrap-anywhere" translate="no">
                  {tool.effective.path}
                </p>
                {tool.effective.target && (
                  <p className="text-xs text-muted wrap-anywhere">
                    {t("desktop_shell.known_link", { path: tool.effective.target })}
                  </p>
                )}
                <Details details={versions?.[tool.effective.path]?.details} />
                {tool.shadowed.map((copy) => (
                  <div key={copy.path} className="mt-1 text-xs text-muted wrap-anywhere">
                    <span className="shell-pill shell-pill-warn mr-1.5">
                      {t("check_command.shadowed")}
                    </span>
                    <span className="font-mono" translate="no">
                      {copy.path}
                    </span>{" "}
                    <CopyVersionText path={copy.path} versions={versions} />{" "}
                    <ManagerText path={copy.path} managers={managers} />
                    <Details details={versions?.[copy.path]?.details} />
                  </div>
                ))}
              </div>
              <Button
                variant="secondary"
                size="xs"
                aria-label={`${t("tools.uninstall.open_folder")}: ${tool.name}`}
                onClick={() => void send({ type: "openFolder", tool })}
              >
                {t("tools.uninstall.open_folder")}
              </Button>
              <Button
                variant="secondary"
                size="xs"
                aria-label={`${t("desktop_shell.known_copy_path")}: ${tool.name}`}
                onClick={() => void send({ type: "copyPath", tool })}
              >
                {t("desktop_shell.known_copy_path")}
              </Button>
            </li>
          ))}
        </ul>
      ) : (
        <p className="text-sm text-muted">
          {t(loading ? "desktop_shell.loading" : "desktop_shell.known_tools_empty")}
        </p>
      )}
    </section>
  );
}
