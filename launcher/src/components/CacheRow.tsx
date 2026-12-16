import { useEffect, useState, type ReactNode } from "react";
import SettingsRow from "./SettingsRow";
import { useT } from "../i18n";
import { clearCache, getCacheSize, type ClearReport } from "../lib/cache";
import { formatBytes } from "../lib/format";
import { reportError } from "../lib/log";

/** Размер кэша: `null` — ещё не пришёл, `"failed"` — узнать не удалось. */
type Size = number | null | "failed";

type Outcome = { ok: true; report: ClearReport } | { ok: false; error: string };

/**
 * Строка «Кэш» на странице настроек (T-1.6): сколько занято и кнопка «Очистить кэш».
 * Подсчёт и удаление — в Rust (`cache.rs`), здесь только показ.
 */
export default function CacheRow() {
  const t = useT();
  const [size, setSize] = useState<Size>(null);
  const [clearing, setClearing] = useState(false);
  const [outcome, setOutcome] = useState<Outcome | null>(null);

  useEffect(() => {
    let active = true;
    getCacheSize()
      // Если очистка успела закончиться раньше, её размер свежее — его не трогаем.
      .then((bytes) => {
        if (active) {
          setSize((current) => (current === null ? bytes : current));
        }
      })
      .catch((err: unknown) => {
        reportError("get_cache_size", err);
        if (active) {
          setSize((current) => (current === null ? "failed" : current));
        }
      });
    return () => {
      active = false;
    };
  }, []);

  const clear = async (): Promise<void> => {
    setClearing(true);
    setOutcome(null);
    try {
      const report = await clearCache();
      setSize(report.remaining_bytes);
      setOutcome({ ok: true, report });
    } catch (err) {
      reportError("clear_cache", err);
      setOutcome({ ok: false, error: String(err) });
    } finally {
      setClearing(false);
    }
  };

  let sizeText: string;
  if (size === null) {
    sizeText = "—";
  } else if (size === "failed") {
    sizeText = t("cache.sizeUnknown");
  } else {
    sizeText = formatBytes(size);
  }

  let message: ReactNode = null;
  if (outcome && !outcome.ok) {
    message = (
      <span className="settings-status settings-status--error" role="alert">
        {t("cache.error")}: {outcome.error}
      </span>
    );
  } else if (outcome && outcome.report.failed > 0) {
    message = (
      <span className="settings-status settings-status--error" role="alert">
        {t("cache.freed")}: {formatBytes(outcome.report.freed_bytes)}. {t("cache.partial")}:{" "}
        {formatBytes(outcome.report.remaining_bytes)}
      </span>
    );
  } else if (outcome) {
    message = (
      <span className="settings-status" role="status">
        {outcome.report.freed_bytes === 0
          ? t("cache.alreadyEmpty")
          : `${t("cache.freed")}: ${formatBytes(outcome.report.freed_bytes)}`}
      </span>
    );
  }

  return (
    <SettingsRow
      label={t("cache.title")}
      hint={
        <>
          {t("cache.size")}: <span className="settings-number">{sizeText}</span>
          {message}
        </>
      }
    >
      <button
        type="button"
        className="button"
        disabled={clearing}
        aria-busy={clearing}
        onClick={() => void clear()}
      >
        {t("cache.clear")}
      </button>
    </SettingsRow>
  );
}
