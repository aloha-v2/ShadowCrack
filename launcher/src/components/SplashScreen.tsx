import { useT, type TranslationKey } from "../i18n";

const STEPS: TranslationKey[] = ["splash.step1", "splash.step2", "splash.step3", "splash.step4"];

interface Props {
  /** Запускает прокрутку строк статуса. */
  running: boolean;
  /** Плавно скрывает экран. */
  leaving: boolean;
}

// T-0.9: экран загрузки. Строки статуса декоративные: они показывают этапы запуска.
export default function SplashScreen({ running, leaving }: Props) {
  const t = useT();
  const className = ["splash", running ? "splash--running" : "", leaving ? "splash--leaving" : ""]
    .filter(Boolean)
    .join(" ");

  return (
    <div className={className} role="status">
      <div className="splash__spinner" />
      <div className="splash__title">{t("splash.title")}</div>
      <div className="splash__steps">
        <ul className="splash__list">
          {STEPS.map((key) => (
            <li key={key} className="splash__step">
              {t(key)}
            </li>
          ))}
        </ul>
      </div>
    </div>
  );
}
