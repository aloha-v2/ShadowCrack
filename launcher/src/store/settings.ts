import { create } from "zustand";
import { resolveLanguage, setLanguage } from "../i18n";
import { reportError } from "../lib/log";
import { getSettings, updateSettings, type Settings, type SettingsPatch } from "../lib/settings";
import { applyTheme } from "../lib/theme";

interface SettingsState {
  /** `null`, пока настройки не прочитаны или прочитать их не удалось. */
  settings: Settings | null;
  /** Идёт запрос к Rust: элементы управления на это время блокируются. */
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
  applyTheme(settings.theme);
  setLanguage(resolveLanguage(settings.language));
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

export const useSettingsStore = create<SettingsState>((set) => ({
  settings: null,
  saving: false,
  saveError: null,
  loadFailed: false,

  load: async () => {
    try {
      const settings = await runExclusive(() => getSettings());
      set({ settings, loadFailed: false });
      applyToUi(settings);
    } catch (err) {
      reportError("get_settings", err);
      set({ loadFailed: true });
    }
  },

  update: (patch) =>
    runExclusive(async () => {
      set({ saving: true });
      try {
        const settings = await updateSettings(patch);
        set({ settings, saveError: null });
        applyToUi(settings);
        return true;
      } catch (err) {
        reportError("update_settings", err);
        set({ saveError: describe(err) });
        return false;
      } finally {
        set({ saving: false });
      }
    }),
}));
