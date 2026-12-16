import { invoke } from "@tauri-apps/api/core";

// T-1.5: зеркало `AppInfo` из `src-tauri/src/about.rs`.

export interface AppInfo {
  creator: string;
  /** Дата создания, `YYYY.MM.DD`. */
  created: string;
  /** Дата установки, `YYYY.MM.DD`; `null` — не записана. */
  installed: string | null;
  version: string;
  /** Адрес страницы проекта — только для показа; открывает её `openProjectPage()`. */
  project_url: string;
}

/** Данные блока «О приложении». Вне Tauri обещание отклоняется. */
export function getAppInfo(): Promise<AppInfo> {
  return invoke<AppInfo>("get_app_info");
}

/** Открывает страницу проекта на GitHub в браузере по умолчанию. Ошибка — строка с причиной. */
export function openProjectPage(): Promise<void> {
  return invoke<void>("open_project_page");
}
