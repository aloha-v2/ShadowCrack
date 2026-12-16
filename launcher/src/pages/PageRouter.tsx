import { useEffect, useState, type ReactNode } from "react";
import { routeKey, routeOrder, useRoute, type Route } from "../lib/router";
import HomePage from "./HomePage";
import GamePage from "./GamePage";
import LibraryPage from "./LibraryPage";
import DownloadsPage from "./DownloadsPage";
import StatsPage from "./StatsPage";
import SettingsPage from "./SettingsPage";

/** Должно совпадать с самой долгой анимацией слоя в index.css. */
const TRANSITION_MS = 340;

function renderRoute(route: Route): ReactNode {
  switch (route.name) {
    case "home":
      return <HomePage />;
    case "game":
      return <GamePage id={route.id} />;
    case "library":
      return <LibraryPage />;
    case "downloads":
      return <DownloadsPage />;
    case "stats":
      return <StatsPage />;
    case "settings":
      return <SettingsPage />;
  }
}

interface Layer {
  key: string;
  route: Route;
}

type Direction = "forward" | "back";

interface Stage {
  current: Layer;
  /** Уходящая страница: доживает до конца анимации. */
  leaving: Layer | null;
  direction: Direction;
  /** Класс анимации текущей страницы; сохраняется после ухода старой, иначе анимация перезапустится. */
  enter: "fade" | "in-right" | "in-left";
}

// T-0.7: переход между страницами. Вправо по доку (Главная → Библиотека) новая страница
// въезжает справа, влево — слева; старая уезжает в противоположную сторону.
//
// Маршрут приходит пропсом, а не через useRoute(): здесь состояние подгоняется во время рендера
// (setStage при смене маршрута). В React 18.3 это ломает учёт useSyncExternalStore в том же
// компоненте: повторный проход рендера переиспользует хук, эффект обновления подписки не ставится,
// и переход к значению хеша, при котором страница была смонтирована, перестаёт доходить до роутера.
export default function PageRouter() {
  const route = useRoute();
  return <Stage route={route} />;
}

function Stage({ route }: { route: Route }) {
  const key = routeKey(route);
  const [stage, setStage] = useState<Stage>({
    current: { key, route },
    leaving: null,
    direction: "forward",
    enter: "fade",
  });

  // Смена маршрута обрабатывается прямо при рендере (без лишнего кадра со старой страницей).
  if (stage.current.key !== key) {
    const direction: Direction =
      routeOrder(route) >= routeOrder(stage.current.route) ? "forward" : "back";
    setStage({
      current: { key, route },
      leaving: stage.current,
      direction,
      enter: direction === "forward" ? "in-right" : "in-left",
    });
  }

  const hasLeaving = stage.leaving !== null;
  useEffect(() => {
    if (!hasLeaving) {
      return undefined;
    }
    const id = window.setTimeout(() => setStage((s) => ({ ...s, leaving: null })), TRANSITION_MS);
    return () => window.clearTimeout(id);
  }, [hasLeaving, stage.current.key]);

  const { current, leaving, direction, enter } = stage;

  return (
    <div className="stage">
      {leaving && (
        <div
          key={leaving.key}
          className={`layer layer--out-${direction === "forward" ? "left" : "right"}`}
          aria-hidden="true"
        >
          {renderRoute(leaving.route)}
        </div>
      )}
      <div
        key={current.key}
        className={`layer layer--${enter}`}
      >
        {renderRoute(current.route)}
      </div>
    </div>
  );
}
