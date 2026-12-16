import { getCurrentWindow } from "@tauri-apps/api/window";
import { useT } from "../i18n";
import { reportError } from "../lib/log";

// T-0.5: кастомная шапка окна.
// «Закрыть» пока закрывает окно; сворачивание в трей — T-7.1.

async function run(action: "minimize" | "close"): Promise<void> {
  try {
    const win = getCurrentWindow();
    if (action === "minimize") {
      await win.minimize();
    } else {
      await win.close();
    }
  } catch (err) {
    reportError(`window.${action}`, err);
  }
}

export default function Header() {
  const t = useT();
  return (
    <header className="header" data-tauri-drag-region>
      <div className="header__brand">
        <img className="header__logo" src="/icon.png" alt="" draggable={false} />
        <span className="header__name">ShadowCrack</span>
      </div>
      <div className="header__spacer" data-tauri-drag-region />
      <div className="header__controls">
        <button
          className="header__btn"
          type="button"
          aria-label={t("header.minimize")}
          onClick={() => void run("minimize")}>
          <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true">
            <path d="M2 6h8" stroke="currentColor" strokeWidth="1.2" strokeLinecap="round" />
          </svg>
        </button>
        <button
          className="header__btn header__btn--close"
          type="button"
          aria-label={t("header.close")}
          onClick={() => void run("close")}
        >
          <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true">
            <path
              d="M2.5 2.5l7 7M9.5 2.5l-7 7"
              stroke="currentColor"
              strokeWidth="1.2"
              strokeLinecap="round"
            />
          </svg>
        </button>
      </div>
    </header>
  );
}
