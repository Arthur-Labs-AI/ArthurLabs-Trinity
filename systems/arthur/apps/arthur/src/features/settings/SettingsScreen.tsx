import { useArthurClient } from "../../hooks/use-arthur-client";
import { AppearanceSettings } from "./AppearanceSettings";
import { AiVoiceSettings } from "../setup/AiVoiceSettings";
import { SemanticRecallSettings } from "../recall/SemanticRecallSettings";
import { EvolutionSettings } from "../evolution/EvolutionSettings";
import { useNavigation } from "../../app/navigation";
import { SyncSettings } from "./SyncSettings";
import { useRuntimeInfo } from "./use-runtime-info";
import "./settings.css";
import { useT } from "../../i18n";

export function SettingsScreen() {
  const t = useT();
  const client = useArthurClient();
  const state = useRuntimeInfo();
  const { go } = useNavigation();

  return (
    <div className="settings">
      <div className="page-head settings-heading">
        <h1>{t("Settings")}</h1>
      </div>

      <nav className="settings-jump" aria-label={t("Settings sections")}>
        <a href="#sync-heading">{t("Sync")}</a>
        <a href="#appearance-heading">{t("Appearance")}</a>
        <a href="#ai-heading">{t("AI & Voice")}</a>
        <a href="#recall-heading">{t("Semantic Recall")}</a>
        <a href="#evolution-heading">{t("Thought Evolution")}</a>
        <a href="#about-heading">{t("About")}</a>
      </nav>

      <section className="sec desktop-sync" aria-labelledby="sync-heading">
        <div className="sec-h">
          <h3 id="sync-heading">{t("Sync")}</h3>
        </div>
        <SyncSettings variant="desktop" />
      </section>

      <section className="sec" aria-labelledby="appearance-heading">
        <div className="sec-h">
          <h3 id="appearance-heading">{t("Appearance")}</h3>
        </div>
        <AppearanceSettings />
      </section>

      <section className="sec" aria-labelledby="ai-heading">
        <div className="sec-h">
          <h3 id="ai-heading">{t("AI & Voice")}</h3>
        </div>
        <AiVoiceSettings variant="desktop" />
      </section>

      <section className="sec" aria-labelledby="recall-heading">
        <div className="sec-h">
          <h3 id="recall-heading">{t("Semantic Recall")}</h3>
        </div>
        <SemanticRecallSettings variant="desktop" />
      </section>

      <section className="sec" aria-labelledby="evolution-heading">
        <div className="sec-h">
          <h3 id="evolution-heading">{t("Thought Evolution")}</h3>
        </div>
        <EvolutionSettings variant="desktop" onOpenReview={() => go("review")} />
      </section>

      <section className="sec" aria-labelledby="about-heading">
        <div className="sec-h">
          <h3 id="about-heading">{t("About")}</h3>
        </div>
        <p className="serif" style={{ fontSize: 17, marginBottom: 12 }}>
          {t("A.R.T.H.U.R. Cognitive Runtime")}
        </p>
        <p className="note">{t("Knowledge stored locally. Captures and everything Arthur organizes from them live on this device.")}</p>
        {state.status === "loading" && <p role="status">{t("Loading runtime information…")}</p>}
        {state.status === "error" && (
          <p role="alert" className="alert">
            {t("Could not read runtime information:")} {state.message}
          </p>
        )}
        {state.status === "ready" && (
          <dl className="kv">
            <dt>{t("Client")}</dt>
            <dd>{client.kind}</dd>
            <dt>{t("Platform")}</dt>
            <dd>{state.info.platform}</dd>
            <dt>{t("App version")}</dt>
            <dd>{state.info.appVersion}</dd>
          </dl>
        )}
      </section>
    </div>
  );
}
