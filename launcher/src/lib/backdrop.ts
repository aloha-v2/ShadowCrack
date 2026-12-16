import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { reportError } from "./log";

export type Backdrop = "mica" | "acrylic" | "solid";

interface WindowStyle {
  backdrop: Backdrop;
  /** Радиус углов в px, который согласован с системным скруглением окна. */
  radius: number;
}

/** Ждёт один кадр, чтобы показанное окно не мигало неотрисованным содержимым. */
function nextPaint(): Promise<void> {
  return new Promise((resolve) => requestAnimationFrame(() => resolve()));
}

/**
 * Узнаёт у Rust эффект фона и радиус углов, применяет их к <html>
 * и показывает окно (оно создаётся скрытым).
 */
export async function initWindowStyle(): Promise<void> {
  const root = document.documentElement;
  try {
    const style = await invoke<WindowStyle>("get_window_style");
    root.dataset.backdrop = style.backdrop;
    root.style.setProperty("--window-radius-base", `${style.radius}px`);
  } catch (err) {
    // Вне Tauri или при ошибке остаётся непрозрачный фон по умолчанию.
    reportError("get_window_style", err);
  }

  await nextPaint();
  try {
    await getCurrentWindow().show();
  } catch (err) {
    reportError("window.show", err);
  }
  // Для замера скорости запуска: время от начала загрузки страницы до показа окна.
  console.info(`Окно показано через ${Math.round(performance.now())} мс после старта страницы`);
}

/** Загрузка закончилась: фон окна плавно становится темнее. */
export function markReady(): void {
  document.documentElement.dataset.ready = "true";
}
