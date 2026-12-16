import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import Header from "./components/Header";
import SplashScreen from "./components/SplashScreen";
import Dock from "./components/Dock";
import PageRouter from "./pages/PageRouter";
import { initWindowStyle, markReady } from "./lib/backdrop";
import { reportError } from "./lib/log";

/** Длительность экрана загрузки. */
const SPLASH_DURATION_MS = 1600;
/** Длительность плавного скрытия экрана загрузки (совпадает с CSS). */
const SPLASH_FADE_MS = 350;
/** Сколько после последнего resize окно считается «меняющим размер». */
const RESIZE_SETTLE_MS = 700;

// Следит за размером окна:
//  - data-maximized — убирает скругление в развёрнутом окне;
//  - data-resizing — пока окно меняет размер, фон почти непрозрачный: размытие Windows
//    (Acrylic) запаздывает за размером окна, и без этого видна «старая» область эффекта.
function useWindowSizeFlags(): void {
  useEffect(() => {
    const root = document.documentElement;
    let disposed = false;
    let unlisten: (() => void) | undefined;
    let settleTimer: number | undefined;

    // Мгновенная оценка по размеру окна (событие resize приходит сразу).
    const onResize = (): void => {
      const fills =
        window.innerWidth >= screen.availWidth - 1 &&
        window.innerHeight >= screen.availHeight - 1;
      root.dataset.maximized = String(fills);
      root.dataset.resizing = "true";
      window.clearTimeout(settleTimer);
      settleTimer = window.setTimeout(() => {
        delete root.dataset.resizing;
      }, RESIZE_SETTLE_MS);
    };
    window.addEventListener("resize", onResize);

    try {
      const appWindow = getCurrentWindow();
      // Точное значение от Tauri подтверждает быструю оценку.
      const sync = async (): Promise<void> => {
        try {
          const maximized = await appWindow.isMaximized();
          if (!disposed) {
            root.dataset.maximized = String(maximized);
          }
        } catch (err) {
          reportError("isMaximized", err);
        }
      };

      void sync();
      appWindow
        .onResized(() => void sync())
        .then((fn) => {
          if (disposed) {
            fn();
          } else {
            unlisten = fn;
          }
        })
        .catch((err: unknown) => reportError("onResized", err));
    } catch {
      // Запуск вне Tauri (обычный браузер) — остаётся только быстрая оценка.
    }

    return () => {
      disposed = true;
      unlisten?.();
      window.clearTimeout(settleTimer);
      window.removeEventListener("resize", onResize);
    };
  }, []);
}

type Phase = "waiting" | "running" | "leaving" | "done";

export default function App() {
  useWindowSizeFlags();
  const [phase, setPhase] = useState<Phase>("waiting");

  useEffect(() => {
    let cancelled = false;
    const timers: number[] = [];

    void initWindowStyle().then(() => {
      if (cancelled) {
        return;
      }
      setPhase("running");
      timers.push(
        window.setTimeout(() => {
          setPhase("leaving");
          markReady();
          timers.push(window.setTimeout(() => setPhase("done"), SPLASH_FADE_MS));
        }, SPLASH_DURATION_MS),
      );
    });

    return () => {
      cancelled = true;
      timers.forEach((id) => window.clearTimeout(id));
    };
  }, []);

  return (
    <div className="window">
      <Header />
      <Dock visible={phase === "leaving" || phase === "done"} />
      <main className="content">
        {(phase === "leaving" || phase === "done") && <PageRouter />}
        {phase !== "done" && (
          <SplashScreen running={phase !== "waiting"} leaving={phase === "leaving"} />
        )}
      </main>
    </div>
  );
}
