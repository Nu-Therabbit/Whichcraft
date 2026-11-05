import { useCallback, useEffect } from "react";
import { ToolsSettings } from "../../components/ToolsPanel/ToolsSettings";
import { useAppServices } from "../../composition/AppServicesContext";
import { Button } from "../../components/ui/Button";
import { SegmentedControl } from "../../components/ui/SegmentedControl";
import { useAccent } from "../../hooks/useAccent";
import { useI18n } from "../../hooks/useI18n";
import { useTheme, type Theme } from "../../hooks/useTheme";
import { ACCENTS, type Accent } from "../../lib/themeDocument";
import { useTools } from "../tools/ToolsContext";
import { useShellEnvironmentUi } from "./ShellEnvironmentUiContext";

const SOURCE_URL = "https://github.com/Nu-Therabbit/Whichcraft";

const ACCENT_SWATCH: Record<Accent, string> = {
  emerald: "#059669",
  blue: "#2563eb",
  plum: "#6b4a9e",
  pink: "#be185d",
  graphite: "#52525b",
};

function Appearance() {
  const { t } = useI18n();
  const { theme, toggle } = useTheme();
  const { accent, setAccent } = useAccent();
  return (
    <section className="mb-6">
      <h2 className="shell-section-title mb-2">{t("desktop_shell.appearance")}</h2>
      <div className="shell-panel">
        <div className="shell-panel-row shell-setting-row">
          <span className="min-w-0 flex-1">
            <span className="block font-medium">{t("desktop_shell.theme")}</span>
            <span className="block text-xs text-muted">{t("desktop_shell.theme_hint")}</span>
          </span>
          <SegmentedControl<Theme>
            aria-label={t("desktop_shell.theme")}
            value={theme}
            options={[
              { value: "light", label: t("desktop_shell.theme_light") },
              { value: "dark", label: t("desktop_shell.theme_dark") },
            ]}
            onChange={(next) => {
              if (next !== theme) toggle();
            }}
          />
        </div>
        <div className="shell-panel-row shell-setting-row flex-wrap">
          <span className="min-w-0 flex-1">
            <span className="block font-medium">{t("desktop_shell.accent")}</span>
            <span className="block text-xs text-muted">{t("desktop_shell.accent_hint")}</span>
          </span>
          <SegmentedControl<Accent>
            aria-label={t("desktop_shell.accent")}
            value={accent}
            options={ACCENTS.map((id) => ({ value: id, label: t(`desktop_shell.accent_${id}`), swatch: ACCENT_SWATCH[id] }))}
            onChange={setAccent}
          />
        </div>
      </div>
    </section>
  );
}

export function ShellSettingsView() {
  const { t } = useI18n();
  const { state, dispatch } = useTools();
  const { platform, environment } = useAppServices();
  const { setDialog } = useShellEnvironmentUi();
  const settings = state.settings;
  const pickFolder = useCallback((defaultPath?: string) => platform.pickFolder(defaultPath), [platform]);
  const pathsExist = useCallback((paths: string[]) => environment.validatePaths(paths), [environment]);

  useEffect(() => {
    if (!settings && !state.loading) dispatch({ type: "refresh" });
  }, [dispatch, settings, state.loading]);
  const busy = state.install.busy || state.plan.applying || state.loading;

  return (
    <div className="shell-scroll shell-settings" data-testid={settings ? "shell-settings-ready" : undefined}>
      <p className="my-3 text-muted">{t("desktop_shell.settings_intro")}</p>
      <Appearance />
      {settings ? <ToolsSettings
        settings={settings}
        busy={busy || state.savingSettings}
        saving={state.savingSettings}
        onSave={(next) => dispatch({ type: "saveSettings", settings: next })}
        pickFolder={pickFolder}
        pathsExist={pathsExist}
      /> : <p className="mt-3 text-dim">{t("desktop_shell.settings_loading")}</p>}
      <section aria-labelledby="shell-settings-about" className="mt-6">
        <h2 id="shell-settings-about" className="shell-section-title mb-2">{t("desktop_shell.about")}</h2>
        <p className="mb-2 text-sm text-muted">{t("catalog.help")}</p>
        <div className="shell-panel flex flex-wrap gap-2 p-3">
          <Button variant="secondary" size="sm" icon="external-link" iconPosition="right"
            title={t("desktop_shell.view_source_title")} onClick={() => void platform.openUrl(SOURCE_URL)}>
            {t("desktop_shell.view_source")}
          </Button>
          <Button variant="secondary" size="sm" onClick={() => setDialog("licenses")}>
            {t("header.licenses")}
          </Button>
        </div>
      </section>
    </div>
  );
}
