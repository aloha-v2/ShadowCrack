import { invoke } from "@tauri-apps/api/core";

export type LogLevel = "info" | "warn" | "error";

function describe(value: unknown): string {
  if (value instanceof Error) {
    return value.stack ?? `${value.name}: ${value.message}`;
  }
  if (typeof value === "string") {
    return value;
  }
  try {
    return JSON.stringify(value);
  } catch {
    return String(value);
  }
}

/** Пишет сообщение в файл лога (через Rust). Вне Tauri молча ничего не делает. */
export function logToFile(level: LogLevel, message: string): void {
  invoke("log_frontend", { level, message }).catch(() => {
    // Нет Tauri (обычный браузер) или лог недоступен — писать больше некуда.
  });
}

/** Ошибка с контекстом: в консоль и в файл лога. */
export function reportError(context: string, err: unknown): void {
  console.error(`${context}:`, err);
  logToFile("error", `${context}: ${describe(err)}`);
}

/** Необработанные ошибки и промисы тоже попадают в лог. */
export function installGlobalErrorLogging(): void {
  window.addEventListener("error", (event) => {
    logToFile("error", `${event.message} (${event.filename}:${event.lineno}:${event.colno})`);
  });
  window.addEventListener("unhandledrejection", (event) => {
    logToFile("error", `unhandled rejection: ${describe(event.reason)}`);
  });
}
