import type { ReactNode } from "react";
import { useT } from "../i18n";

interface Props {
  title: string;
  children?: ReactNode;
}

/** Общая обёртка страницы: заголовок, плавное появление, заглушка «в разработке». */
export default function PageShell({ title, children }: Props) {
  const t = useT();
  return (
    <section className="page">
      <h1 className="page__title">{title}</h1>
      {children ?? <p className="page__empty">{t("page.empty")}</p>}
    </section>
  );
}
