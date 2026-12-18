import { useEffect, useState } from "react";
import Header from "./components/Header";
import SplashScreen from "./components/SplashScreen";
import Dock from "./components/Dock";
import PageRouter from "./pages/PageRouter";
import { initWindowStyle, markReady } from "./lib/backdrop";

/** Длительность экрана загрузки. */
const SPLASH_DURATION_MS = 1600;
/** Длительность плавного скрытия экрана загрузки (совпадает с CSS). */
const SPLASH_FADE_MS = 350;

type Phase = "waiting" | "running" | "leaving" | "done";

export default function App() {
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
    <div className={phase === "done" ? "window" : "window window--opening"}>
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
