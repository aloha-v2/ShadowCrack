import PageShell from "./PageShell";
import { useT } from "../i18n";

interface Props {
  id: string;
}

export default function GamePage({ id }: Props) {
  const t = useT();
  return (
    <PageShell title={t("page.game")}>
      <p className="page__empty">
        {t("page.gameId")}: {id}
      </p>
    </PageShell>
  );
}
