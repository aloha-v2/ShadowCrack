import { create } from "zustand";
import { resolveLanguage, setLanguage, useLanguageStore } from "../i18n";
import { reportError } from "../lib/log";
import { getSettings, updateSettings, type Settings, type SettingsPatch } from "../lib/settings";
import { applyTheme } from "../lib/theme";

interface SettingsState {
  /** `null`, пока настройки не прочитаны или прочитать их не удалось. */
  settings: Settings | null;
  /** Очередь сохранений не пуста. Переключатели при этом остаются активными. */
  saving: boolean;
  /** Сообщение последней неудачной попытки сохранить. */
  saveError: string | null;
  /** В интерфейсе значения по умолчанию, а не из settings.json. */
  loadFailed: boolean;
  load: () => Promise<void>;
  /** Возвращает `false`, если сохранить не удалось (сообщение — в `saveError`). */
  update: (patch: SettingsPatch) => Promise<boolean>;
}

// Тема и язык — не только в сторе: их сразу применяем ко всему интерфейсу.
function applyToUi(settings: Settings): void {
  if (document.documentElement.dataset.theme !== settings.theme) {
    applyTheme(settings.theme);
  }
  const language = resolveLanguage(settings.language);
  if (useLanguageStore.getState().language !== language) {
    setLanguage(language);
  }
}

// Запросы к Rust выполняются по очереди: иначе ответы могут прийти не по порядку,
// и в сторе останутся устаревшие настройки.
let pending: Promise<unknown> = Promise.resolve();

function runExclusive<T>(task: () => Promise<T>): Promise<T> {
  const result = pending.then(task, task);
  pending = result.then(
    () => undefined,
    () => undefined,
  );
  return result;
}

function describe(err: unknown): string {
  return err instanceof Error ? err.message : String(err);
}

export const useSettingsStore = create<SettingsState>((set) => {
  let confirmed: Settings | null = null;
  const queued: SettingsPatch[] = [];

  // Пока Rust сохраняет файл, показываем последний выбор пользователя, а не промежуточные
  // ответы. Ошибка снимает только свой патч — более новые клики не откатываются.
  function sync(flags: Partial<Pick<SettingsState, "saveError" | "loadFailed">> = {}): void {
    const settings = confirmed && { ...confirmed };
    if (settings) {
      for (const patch of queued) {
        if (patch.theme !== undefined) settings.theme = patch.theme;
        if (patch.language !== undefined) settings.language = patch.language;
      }
      applyToUi(settings);
    }
    set({ ...flags, settings, saving: queued.length > 0 });
  }

  return {
    settings: null,
    saving: false,
    saveError: null,
    loadFailed: false,

    load: () =>
      runExclusive(async () => {
        try {
          confirmed = await getSettings();
          sync({ loadFailed: false });
        } catch (err) {
          reportError("get_settings", err);
          set({ loadFailed: true });
        }
      }),

    update: (patch) => {
      queued.push(patch);
      sync();
      return runExclusive(async () => {
        let saveError: string | null = null;
        try {
          confirmed = await updateSettings(patch);
          return true;
        } catch (err) {
          reportError("update_settings", err);
          saveError = describe(err);
          return false;
        } finally {
          queued.shift();
          sync({ saveError });
        }
      });
    },
  };
});
