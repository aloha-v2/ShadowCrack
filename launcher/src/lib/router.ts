import { useSyncExternalStore } from "react";

// Простой роутер на location.hash (#/library, #/game/<id>): шести страниц хватает,
// отдельная библиотека не нужна.

export type Route =
  | { name: "home" }
  | { name: "game"; id: string }
  | { name: "library" }
  | { name: "downloads" }
  | { name: "stats" }
  | { name: "settings" };

export type RouteName = Route["name"];

/** Пути страниц; id игры кодируется, чтобы спецсимволы не ломали разбор. */
export const paths = {
  home: "/",
  game: (id: string): string => `/game/${encodeURIComponent(id)}`,
  library: "/library",
  downloads: "/downloads",
  stats: "/stats",
  settings: "/settings",
} as const;

/** Порядок страниц в доке слева направо; страница игры — «глубже» всех (въезжает справа, уезжает вправо). */
const ROUTE_ORDER: Record<RouteName, number> = {
  home: 0,
  library: 1,
  downloads: 2,
  stats: 3,
  settings: 4,
  game: 5,
};

export function routeOrder(route: Route): number {
  return ROUTE_ORDER[route.name];
}

/** Ключ страницы: при смене ключа запускается анимация перехода. */
export function routeKey(route: Route): string {
  return route.name === "game" ? `game:${route.id}` : route.name;
}

function safeDecode(value: string): string | null {
  try {
    return decodeURIComponent(value);
  } catch {
    return null;
  }
}

/** Разбор хеша в маршрут. Любой неизвестный или битый путь ведёт на главную. */
export function parseHash(hash: string): Route {
  const [section, param] = hash.replace(/^#/, "").split("/").filter(Boolean);
  switch (section) {
    case "game": {
      const id = param === undefined ? null : safeDecode(param);
      return id ? { name: "game", id } : { name: "home" };
    }
    case "library":
      return { name: "library" };
    case "downloads":
      return { name: "downloads" };
    case "stats":
      return { name: "stats" };
    case "settings":
      return { name: "settings" };
    default:
      return { name: "home" };
  }
}

export function navigate(path: string): void {
  window.location.hash = path;
}

function subscribe(onChange: () => void): () => void {
  window.addEventListener("hashchange", onChange);
  return () => window.removeEventListener("hashchange", onChange);
}

function getSnapshot(): string {
  return window.location.hash;
}

export function useRoute(): Route {
  return parseHash(useSyncExternalStore(subscribe, getSnapshot));
}
