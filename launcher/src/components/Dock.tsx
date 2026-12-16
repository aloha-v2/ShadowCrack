import { useRef, useState, type ReactNode } from "react";
import { navigate, paths, useRoute, type RouteName } from "../lib/router";
import { useIndicator } from "../lib/indicator";
import { useT, type TranslationKey } from "../i18n";

// T-0.8: округлая док-панель с навигацией + круглая кнопка поиска, которая раскрывается в поле ввода.
// Выделение активной страницы — один скользящий индикатор (useIndicator), а не мгновенная смена фона у кнопок.
// Автодополнение (T-2.9) и анимация символов (T-2.10) — отдельные пункты.

interface NavItem {
  route: RouteName;
  path: string;
  label: TranslationKey;
  icon: ReactNode;
}

// Иконки в стиле Lucide (ISC): одна сетка 24×24, линия 2, скругления — выглядят ровно и узнаваемо.
const ICON_PROPS = {
  width: 17,
  height: 17,
  viewBox: "0 0 24 24",
  fill: "none",
  stroke: "currentColor",
  strokeWidth: 2,
  strokeLinecap: "round",
  strokeLinejoin: "round",
  "aria-hidden": true,
} as const;

const ITEMS: NavItem[] = [
  {
    route: "home",
    path: paths.home,
    label: "nav.home",
    icon: (
      <svg {...ICON_PROPS}>
        <path d="M15 21v-8a1 1 0 0 0-1-1h-4a1 1 0 0 0-1 1v8" />
        <path d="M3 10a2 2 0 0 1 .709-1.528l7-5.999a2 2 0 0 1 2.582 0l7 5.999A2 2 0 0 1 21 10v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" />
      </svg>
    ),
  },
  {
    route: "library",
    path: paths.library,
    label: "nav.library",
    icon: (
      <svg {...ICON_PROPS}>
        <path d="m16 6 4 14" />
        <path d="M12 6v14" />
        <path d="M8 8v12" />
        <path d="M4 4v16" />
      </svg>
    ),
  },
  {
    route: "downloads",
    path: paths.downloads,
    label: "nav.downloads",
    icon: (
      <svg {...ICON_PROPS}>
        <path d="M12 15V3" />
        <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" />
        <path d="m7 10 5 5 5-5" />
      </svg>
    ),
  },
  {
    route: "stats",
    path: paths.stats,
    label: "nav.stats",
    icon: (
      <svg {...ICON_PROPS}>
        <path d="M3 3v16a2 2 0 0 0 2 2h16" />
        <path d="M18 17V9" />
        <path d="M13 17V5" />
        <path d="M8 17v-3" />
      </svg>
    ),
  },
  {
    route: "settings",
    path: paths.settings,
    label: "nav.settings",
    icon: (
      <svg {...ICON_PROPS}>
        <path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z" />
        <circle cx="12" cy="12" r="3" />
      </svg>
    ),
  },
];

interface Props {
  /** Док скрыт (но место занято), пока идёт экран загрузки. */
  visible: boolean;
}

export default function Dock({ visible }: Props) {
  const t = useT();
  const route = useRoute();
  const trackRef = useRef<HTMLDivElement>(null);
  const buttonRefs = useRef<Partial<Record<RouteName, HTMLButtonElement | null>>>({});
  const { box, animate } = useIndicator({ track: trackRef, items: buttonRefs, current: route.name });

  const [searchOpen, setSearchOpen] = useState(false);
  const [query, setQuery] = useState("");
  const inputRef = useRef<HTMLInputElement>(null);

  const openSearch = (): void => {
    setSearchOpen(true);
    // Фокус после начала раскрытия, чтобы не дёргать анимацию.
    window.setTimeout(() => inputRef.current?.focus(), 60);
  };

  const closeSearch = (): void => {
    setSearchOpen(false);
    setQuery("");
  };

  return (
    <div className={`dock-bar${visible ? " dock-bar--visible" : ""}`} aria-hidden={!visible}>
      <div className="dock-bar__side">
        <div className={`search${searchOpen ? " search--open" : ""}`}>
          <button
            type="button"
            className="search__btn"
            aria-label={t("search.open")}
            aria-expanded={searchOpen}
            tabIndex={visible ? 0 : -1}
            onClick={() => (searchOpen ? inputRef.current?.focus() : openSearch())}
          >
            <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
              <path d="m21 21-4.34-4.34" />
              <circle cx="11" cy="11" r="8" />
            </svg>
          </button>
          <input
            ref={inputRef}
            className="search__input"
            type="text"
            value={query}
            placeholder={t("search.placeholder")}
            aria-label={t("search.placeholder")}
            tabIndex={searchOpen ? 0 : -1}
            spellCheck={false}
            autoComplete="off"
            onChange={(e) => setQuery(e.target.value)}
            onBlur={() => {
              if (query === "") {
                setSearchOpen(false);
              }
            }}
            onKeyDown={(e) => {
              if (e.key === "Escape") {
                closeSearch();
                e.currentTarget.blur();
              }
            }}
          />
        </div>
      </div>

      <nav className="dock" aria-label={t("dock.label")}>
        <div className="dock__track" ref={trackRef}>
          <span
            className={`dock__indicator${animate ? " dock__indicator--animated" : ""}`}
            style={{
              width: box ? box.w : 0,
              transform: `translateX(${box ? box.x : 0}px)`,
              opacity: box ? 1 : 0,
            }}
            aria-hidden="true"
          />
          {ITEMS.map((item) => (
            <button
              key={item.route}
              ref={(el) => {
                buttonRefs.current[item.route] = el;
              }}
              type="button"
              className={`dock__item${route.name === item.route ? " dock__item--active" : ""}`}
              aria-current={route.name === item.route ? "page" : undefined}
              tabIndex={visible ? 0 : -1}
              onClick={() => navigate(item.path)}
            >
              {item.icon}
              <span>{t(item.label)}</span>
            </button>
          ))}
        </div>
      </nav>

      <div className="dock-bar__side" />
    </div>
  );
}
