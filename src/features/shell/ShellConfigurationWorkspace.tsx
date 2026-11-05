import { useI18n } from "../../hooks/useI18n";
import type { ShellConfigurationTab } from "../../lib/shellNavigation";
import { ConfigurationWorkspace } from "../configuration/ConfigurationWorkspace";

const TABS = ["git", "ssh"] as const;

export function ShellConfigurationWorkspace({
  tab,
  onTab,
}: {
  tab: ShellConfigurationTab;
  onTab: (tab: ShellConfigurationTab) => void;
}) {
  const { t } = useI18n();
  return (
    <>
      <div
        className="shell-env-tabs flex gap-1 px-4 py-2 border-b border-rim-subtle shrink-0"
        role="tablist"
        aria-label={t("desktop_shell.nav_git_ssh")}
        onKeyDown={(event) => {
          const next =
            event.key === "Home"
              ? "git"
              : event.key === "End"
                ? "ssh"
                : event.key === "ArrowLeft" || event.key === "ArrowRight"
                  ? tab === "git"
                    ? "ssh"
                    : "git"
                  : null;
          if (!next) return;
          event.preventDefault();
          if (next !== tab) onTab(next);
          document.getElementById(`shell-config-tab-${next}`)?.focus();
        }}
      >
        {TABS.map((id) => (
          <button
            key={id}
            type="button"
            role="tab"
            id={`shell-config-tab-${id}`}
            aria-selected={tab === id}
            aria-controls={`shell-config-panel-${id}`}
            tabIndex={tab === id ? 0 : -1}
            className={`rounded-control px-2.5 py-1 text-sm font-medium ${tab === id ? "bg-selection text-fg" : "text-muted hover:text-fg"}`}
            onClick={() => {
              if (tab !== id) onTab(id);
            }}
          >
            {t(`desktop_shell.config_tab_${id}`)}
          </button>
        ))}
      </div>
      <div
        role="tabpanel"
        id={`shell-config-panel-${tab}`}
        aria-labelledby={`shell-config-tab-${tab}`}
        className="flex min-h-0 flex-1 flex-col"
      >
        <ConfigurationWorkspace
          page={tab === "git" ? "git-config" : "ssh"}
          onNavigate={(page) => onTab(page === "ssh" ? "ssh" : "git")}
        />
      </div>
    </>
  );
}
