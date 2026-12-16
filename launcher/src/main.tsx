import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { applyTheme } from "./lib/theme";
import { installGlobalErrorLogging } from "./lib/log";
import { useSettingsStore } from "./store/settings";
import "./styles/theme.css";
import "./index.css";

/** Сколько ждать настройки от Rust, прежде чем запустить интерфейс со значениями по умолчанию. */
const SETTINGS_TIMEOUT_MS = 2000;

// Тема применяется до первого рендера, чтобы не было мигания; сохранённую тему и язык
// применяет стор настроек, тоже до первого рендера.
applyTheme("dark");
installGlobalErrorLogging();

async function bootstrap(): Promise<void> {
  const root = document.getElementById("root");
  if (!root) {
    throw new Error("Корневой элемент #root не найден");
  }

  // Окно в это время скрыто, поэтому ожидание незаметно. Вне Tauri (обычный браузер)
  // запрос сразу отклоняется — запускаемся с значениями по умолчанию.
  await Promise.race([
    useSettingsStore.getState().load(),
    new Promise<void>((resolve) => window.setTimeout(resolve, SETTINGS_TIMEOUT_MS)),
  ]);

  ReactDOM.createRoot(root).render(
    <React.StrictMode>
      <App />
    </React.StrictMode>,
  );
}

void bootstrap();
