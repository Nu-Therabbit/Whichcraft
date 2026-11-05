import { Button } from "../../components/ui/Button";
import { Icon } from "../../components/ui/Icon";
import { Select } from "../../components/ui/Select";
import { LANGUAGE_OPTIONS, useI18n, type Language } from "../../hooks/useI18n";
import { useAppServices } from "../../composition/AppServicesContext";
import { useUpdateCheck } from "../../hooks/useUpdateCheck";
export function ShellAppHeaderActions() {
  const { t, language, setLanguage } = useI18n();
  const { platform } = useAppServices();
  const updateInfo = useUpdateCheck(platform);

  return (
    <div className="shell-header-actions flex items-center gap-2 text-xs text-dim">
      {updateInfo && (
        <Button
          variant="ghost"
          size="xs"
          icon="info"
          onClick={() => void platform.openUrl(updateInfo.url)}
          title={t("header.update_available_title")}
          className="text-accent"
        >
          {t("header.update_available", { version: updateInfo.version })}
        </Button>
      )}
      <div className="flex items-center gap-1">
        <Icon name="globe" size={14} className="text-dim shrink-0" aria-hidden />
        <Select
          aria-label={t("ui.language")}
          value={language}
          onValueChange={(v) => setLanguage(v as Language)}
          options={LANGUAGE_OPTIONS}
          density="compact"
          className="text-xs"
        />
      </div>
    </div>
  );
}
