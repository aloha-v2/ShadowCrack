import { invoke } from "@tauri-apps/api/core";

// T-1.6: зеркало `ClearReport` из `src-tauri/src/cache.rs`.

export interface ClearReport {
  /** Освобождено байт. */
  freed_bytes: number;
  /** Осталось байт — то, что удалить не удалось (файлы заняты другой программой). */
  remaining_bytes: number;
  /** Сколько файлов и папок верхнего уровня удалились не целиком. */
  failed: number;
}

/** Сколько байт занимает папка кэша. */
export function getCacheSize(): Promise<number> {
  return invoke<number>("get_cache_size");
}

/** Удаляет содержимое папки кэша. Ошибка — строка с причиной. */
export function clearCache(): Promise<ClearReport> {
  return invoke<ClearReport>("clear_cache");
}
