import { invoke } from "@tauri-apps/api/core";
import type { Language } from "../i18n";
import type { Theme } from "./theme";

// T-1.1: зеркало `Settings` из `src-tauri/src/settings/mod.rs`. Имена полей — как в settings.json.

export interface Settings {
  schema_version: number;
  /** Папка установки игр, полный путь. */
  install_dir: string;
  theme: Theme;
  /** `null` — язык определяется по языку системы. */
  language: Language | null;
  /** КБ/с; `null` — без лимита. */
  speed_limit_kbps: number | null;
  discord_presence: boolean;
  autostart: boolean;
  start_minimized: boolean;
  /** `YYYY-MM-DD`; `null`, если дата ещё не записана. */
  install_date: string | null;
}

/** Изменение настроек: поле, которого нет в объекте, не меняется. */
export interface SettingsPatch {
  install_dir?: string;
  theme?: Theme;
  language?: Language | null;
  speed_limit_kbps?: number | null;
  discord_presence?: boolean;
  autostart?: boolean;
  start_minimized?: boolean;
}

/** Текущие настройки. Вне Tauri (обычный браузер) обещание отклоняется. */
export function getSettings(): Promise<Settings> {
  return invoke<Settings>("get_settings");
}

/** Меняет переданные поля, сохраняет файл и возвращает итоговые настройки. */
export function updateSettings(patch: SettingsPatch): Promise<Settings> {
  return invoke<Settings>("update_settings", { patch });
}
