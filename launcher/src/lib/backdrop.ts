import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { reportError } from "./log";

export type Backdrop = "mica" | "acrylic" | "solid";

interface WindowStyle {
  backdrop: Backdrop;
  /** Запасной радиус CSS в px. Если рамку обрезает Windows, он всегда равен нулю. */
  radius: number;
}

/** Ждёт один кадр, чтобы показанное окно не мигало неотрисованным содержимым. */
function nextPaint(): Promise<void> {
  return new Promise((resolve) => requestAnimationFrame(() => resolve()));
}

// В StrictMode React повторно запускает эффекты. Настраиваем и показываем это окно один раз.
let startup: Promise<void> | undefined;

export function initWindowStyle(): Promise<void> {
  return (startup ??= showWindow());
}

/** Применяет стиль к <html> до показа скрытого окна. */
async function showWindow(): Promise<void> {
  const root = document.documentElement;
  try {
    const style = await invoke<WindowStyle>("get_window_style");
    root.dataset.backdrop = style.backdrop;
    root.style.removeProperty("--window-radius");
    if (style.backdrop === "solid" && style.radius > 0) {
      // Только для непрозрачного окна без нативных углов. При привязке к половине
      // экрана занята вся высота или ширина рабочей области, но окно не maximized.
      const syncFallback = (): void => {
        const fitted =
          window.innerHeight >= screen.availHeight - 2 ||
          window.innerWidth >= screen.availWidth - 2;
        root.style.setProperty("--window-radius", fitted ? "0px" : `${style.radius}px`);
      };
      syncFallback();
      window.addEventListener("resize", syncFallback);
      if (import.meta.hot) {
        import.meta.hot.dispose(() => window.removeEventListener("resize", syncFallback));
      }
    }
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
