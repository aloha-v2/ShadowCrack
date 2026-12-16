import type { ReactNode } from "react";

interface Props {
  label: string;
  /** Пояснение под названием. */
  hint?: ReactNode;
  children: ReactNode;
}

/** Строка страницы настроек: слева название и пояснение, справа элемент управления. */
export default function SettingsRow({ label, hint, children }: Props) {
  return (
    <div className="settings-row">
      <div className="settings-row__text">
        <div className="settings-row__label">{label}</div>
        {hint && <div className="settings-row__hint">{hint}</div>}
      </div>
      <div className="settings-row__control">{children}</div>
    </div>
  );
}
