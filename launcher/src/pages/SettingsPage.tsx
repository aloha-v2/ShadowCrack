import { open } from "@tauri-apps/plugin-dialog";
import PageShell from "./PageShell";
import AboutPanel from "../components/AboutPanel";
import CacheRow from "../components/CacheRow";
import Segmented from "../components/Segmented";
import SettingsRow from "../components/SettingsRow";
import { LANGUAGE_OPTIONS, useLanguageStore, useT } from "../i18n";
import { reportError } from "../lib/log";
import type { Theme } from "../lib/theme";
import { useSettingsStore } from "../store/settings";

// T-1.2: тема, язык и папка установки; T-1.6: кэш; T-1.5: «О приложении». Остальные настройки — по своим пунктам TODO.
export default function SettingsPage() {
  const t = useT();
  const settings = useSettingsStore((state) => state.settings);
  const saving = useSettingsStore((state) => state.saving);
  const saveError = useSettingsStore((state) => state.saveError);
  const loadFailed = useSettingsStore((state) => state.loadFailed);
  const update = useSettingsStore((state) => state.update);
  const language = useLanguageStore((state) => state.language);

  const changeInstallDir = async (): Promise<void> => {
    try {
      const selected = await open({
        title: t("settings.installDir"),
        directory: true,
        multiple: false,
        defaultPath: settings?.install_dir,
      });
      // null — диалог закрыт без выбора.
      if (typeof selected === "string") {
        await update({ install_dir: selected });
      }
    } catch (err) {
      reportError("dialog.open", err);
    }
  };

  return (
    <PageShell title={t("nav.settings")}>
      <div className="settings-panel">
        <SettingsRow
          label={t("settings.installDir")}
          hint={settings && (
            <span className="settings-path" title={settings.install_dir}>
              {settings.install_dir}
            </span>
          )}
        >
          <button
            type="button"
            className="button"
            disabled={!settings || saving}
            onClick={() => void changeInstallDir()}
          >
            {t("settings.change")}
          </button>
        </SettingsRow>
        <SettingsRow label={t("settings.theme")} hint={t("settings.themeHint")}>
          <Segmented
            label={t("settings.theme")}
            options={[
              { value: "dark", label: t("theme.dark") },
              { value: "light", label: t("theme.light") },
            ]}
            value={settings?.theme ?? "dark"}
            onChange={(theme: Theme) => void update({ theme })}
            disabled={!settings || saving}
          />
        </SettingsRow>
        <SettingsRow label={t("settings.language")}>
          <Segmented
            label={t("settings.language")}
            options={LANGUAGE_OPTIONS}
            value={language}
            onChange={(lang) => void update({ language: lang })}
            disabled={!settings || saving}
          />
        </SettingsRow>
        <CacheRow />
      </div>
      {loadFailed && (
        <p className="settings-message" role="alert">
          {t("settings.loadError")}
        </p>
      )}
      {saveError && (
        <p className="settings-message" role="alert">
          {t("settings.saveError")}: {saveError}
        </p>
      )}
      <AboutPanel />
    </PageShell>
  );
}
