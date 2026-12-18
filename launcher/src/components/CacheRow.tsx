import { useEffect, useState } from "react";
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
  const [noticeId, setNoticeId] = useState(0);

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
    if (clearing) return;
    // До ответа оставляем предыдущий результат на месте, даже при повторном клике.
    setClearing(true);
    try {
      const report = await clearCache();
      setSize(report.remaining_bytes);
      setOutcome({ ok: true, report });
    } catch (err) {
      reportError("clear_cache", err);
      setOutcome({ ok: false, error: String(err) });
    } finally {
      // Новый ключ повторяет анимацию, даже если кэш уже был пуст.
      setNoticeId((id) => id + 1);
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

  let message = "";
  let detail: string | undefined;
  const isError = outcome !== null && (!outcome.ok || outcome.report.failed > 0);
  if (outcome && !outcome.ok) {
    message = `${t("cache.error")}: ${outcome.error}`;
  } else if (outcome) {
    const { freed_bytes, failed, remaining_bytes } = outcome.report;
    const freed = `${t("cache.freed")}: ${formatBytes(freed_bytes)}`;
    if (failed > 0) {
      const left = formatBytes(remaining_bytes);
      message = `${freed}. ${t("cache.notDeleted")}: ${left}`;
      detail = `${freed}. ${t("cache.partial")}: ${left}`;
    } else {
      message = freed_bytes === 0 ? t("cache.alreadyEmpty") : freed;
    }
  }

  return (
    <SettingsRow
      label={t("cache.title")}
      hint={
        <div className="cache-summary">
          <span className="settings-number">
            {t("cache.size")}: {sizeText}
          </span>
          <span
            className={`cache-result${isError ? " cache-result--error" : ""}`}
            role={isError ? "alert" : "status"}
            aria-atomic="true"
            aria-label={detail}
            aria-busy={clearing}
          >
            {message && (
              <span key={noticeId} className="cache-result__message" title={detail ?? message}>
                {message}
              </span>
            )}
          </span>
        </div>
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
