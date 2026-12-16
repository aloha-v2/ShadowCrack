import PageShell from "./PageShell";
import { useT } from "../i18n";

export default function HomePage() {
  const t = useT();
  return <PageShell title={t("nav.home")} />;
}
