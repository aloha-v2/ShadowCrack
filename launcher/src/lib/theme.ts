export type Theme = "dark" | "light";

/** Применяет тему: меняет data-theme на <html>, остальное делают CSS-переменные. */
export function applyTheme(theme: Theme): void {
  document.documentElement.dataset.theme = theme;
}
