import { useEffect, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { Group } from "../components/ui";
import { useI18n } from "../i18n";

export default function AboutScreen() {
  const { t } = useI18n();
  const [version, setVersion] = useState("");
  useEffect(() => {
    getVersion().then(setVersion).catch(() => setVersion(""));
  }, []);
  return (
    <div className="screen">
      <header className="screen-head">
        <h1>{t("nav.about")}</h1>
      </header>
      <Group padded>
        <div className="stack">
          <span className="srow-label">
            <span>{t("app.name")}</span>
            <span className="hint num">{version && t("about.version", { v: version })}</span>
          </span>
          <p>{t("about.tagline")}</p>
          <p className="hint">{t("about.privacy")}</p>
          <p className="hint">{t("about.responsible")}</p>
          <p className="hint">{t("about.license")}</p>
        </div>
      </Group>
    </div>
  );
}
