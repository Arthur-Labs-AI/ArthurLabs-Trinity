import { AppearanceSettings } from "../settings/AppearanceSettings";
import { Icon } from "../../components/icons";
import { useArthurClient } from "../../hooks/use-arthur-client";
import { AiVoiceSettings } from "../setup/AiVoiceSettings";
import { SemanticRecallSettings } from "../recall/SemanticRecallSettings";
import { EvolutionSettings } from "../evolution/EvolutionSettings";
import { SyncSettings } from "../settings/SyncSettings";
import { useRuntimeInfo } from "../settings/use-runtime-info";
import { useMobileNav } from "./mobile-nav";
import { useT } from "../../i18n";

/** Only what is true today: where knowledge lives, what leaves the device, and what is installed. */
export function MobileSettings() {
  const t = useT();
  const client = useArthurClient();
  const state = useRuntimeInfo();
  const { closePage, openReview } = useMobileNav();

  return (
    <div className="m-page" role="region" aria-label={t("Settings")}>
      <div className="m-page-top">
        <button type="button" className="m-iconbtn" aria-label={t("Back")} onClick={closePage}>
          <Icon name="back" />
        </button>
      </div>
      <div className="m-scroll">
        <header className="m-head">
          <div>
            <h1>{t("Settings")}</h1>
            <p className="m-sub">{t("About this installation")}</p>
          </div>
        </header>
        <section className="m-set" aria-labelledby="m-set-knowledge">
          <h2 id="m-set-knowledge">{t("Your knowledge")}</h2>
          <p>{t("Knowledge stored locally. Captures and everything Arthur organizes from them live on this device.")}</p>
        </section>
        <section className="m-set" aria-labelledby="m-set-appearance">
          <h2 id="m-set-appearance">{t("Appearance")}</h2>
          <AppearanceSettings />
        </section>
        <section className="m-set" aria-labelledby="m-set-ai">
          <h2 id="m-set-ai">{t("AI & Voice")}</h2>
          <AiVoiceSettings variant="mobile" />
        </section>
        <section className="m-set" aria-labelledby="m-set-recall">
          <h2 id="m-set-recall">{t("Semantic Recall")}</h2>
          <SemanticRecallSettings variant="mobile" />
        </section>
        <section className="m-set" aria-labelledby="m-set-evolution">
          <h2 id="m-set-evolution">{t("Thought Evolution")}</h2>
          <EvolutionSettings variant="mobile" onOpenReview={openReview} />
        </section>
        <section className="m-set" aria-labelledby="m-set-sync">
          <h2 id="m-set-sync">{t("Sync")}</h2>
          <SyncSettings variant="mobile" />
        </section>
        <section className="m-set" aria-labelledby="m-set-about">
          <h2 id="m-set-about">{t("About")}</h2>
          <p className="serif m-product">{t("A.R.T.H.U.R. Cognitive Runtime")}</p>
          {state.status === "loading" && <p role="status">{t("Loading runtime information…")}</p>}
          {state.status === "error" && (
            <p role="alert" className="m-note-block err">
              {t("Could not read runtime information:")} {state.message}
            </p>
          )}
          {state.status === "ready" && (
            <dl className="m-kv">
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
    </div>
  );
}
