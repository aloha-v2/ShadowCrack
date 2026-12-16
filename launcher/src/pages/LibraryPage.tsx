import PageShell from "./PageShell";
import { useT } from "../i18n";

export default function LibraryPage() {
  const t = useT();
  return <PageShell title={t("nav.library")} />;
}
