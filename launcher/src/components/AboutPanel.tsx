import { useEffect, useId, useState } from "react";
import SettingsRow from "./SettingsRow";
import { useT } from "../i18n";
import { getAppInfo, openProjectPage, type AppInfo } from "../lib/about";
import { reportError } from "../lib/log";

/** Пока данные не пришли (или не пришли вовсе). */
const EMPTY = "—";

/**
 * Блок «О приложении» на странице настроек (T-1.5). Значения и открытие ссылки —
 * в Rust (`about.rs`), здесь только показ.
 */
export default function AboutPanel() {
  const t = useT();
  const titleId = useId();
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [opening, setOpening] = useState(false);
  const [openError, setOpenError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    getAppInfo()
      .then((value) => {
        if (active) {
          setInfo(value);
        }
      })
      .catch((err: unknown) => reportError("get_app_info", err));
    return () => {
      active = false;
    };
  }, []);

  const openGitHub = async (): Promise<void> => {
    setOpening(true);
    setOpenError(null);
    try {
      await openProjectPage();
    } catch (err) {
      reportError("open_project_page", err);
      setOpenError(String(err));
    } finally {
      setOpening(false);
    }
  };

  const installed = info === null ? EMPTY : (info.installed ?? t("about.notRecorded"));

  return (
    <section className="settings-section" aria-labelledby={titleId}>
      <h2 id={titleId} className="settings-section__title">
        {t("about.title")}
      </h2>
      <div className="settings-panel">
        <SettingsRow label={t("about.creator")}>
          <span className="settings-value">{info?.creator ?? EMPTY}</span>
        </SettingsRow>
        <SettingsRow label={t("about.created")}>
          <span className="settings-value">{info?.created ?? EMPTY}</span>
        </SettingsRow>
        <SettingsRow label={t("about.installed")}>
          <span className="settings-value">{installed}</span>
        </SettingsRow>
        <SettingsRow label={t("about.version")}>
          <span className="settings-value">{info?.version ?? EMPTY}</span>
        </SettingsRow>
        <SettingsRow
          label={t("about.projectPage")}
          hint={info && <span className="settings-path">{info.project_url}</span>}
        >
          <button
            type="button"
            className="button"
            disabled={opening}
            onClick={() => void openGitHub()}
          >
            {t("about.github")}
          </button>
        </SettingsRow>
      </div>
      {openError && (
        <p className="settings-message" role="alert">
          {t("about.openError")}: {openError}
        </p>
      )}
    </section>
  );
}
