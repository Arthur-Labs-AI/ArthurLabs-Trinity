import { useArthurClient } from "../../hooks/use-arthur-client";
import { AppearanceSettings } from "../settings/AppearanceSettings";
import { Icon } from "../../components/icons";
import { AiVoiceSettings } from "../setup/AiVoiceSettings";
import { SyncSettings } from "../settings/SyncSettings";
import { SemanticRecallSettings } from "../recall/SemanticRecallSettings";
import { EvolutionSettings } from "../evolution/EvolutionSettings";
import { useMobileNav } from "./mobile-nav";
import { useT } from "../../i18n";

export function MobileSettings() {
  const t = useT();
  const captureOnly = useArthurClient().kind === "mobile";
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
          <h1>{t("Settings")}</h1>
        </header>
        <section className="m-set" aria-labelledby="m-set-voice">
          <h2 id="m-set-voice">{t("Voice recording")}</h2>
          <AiVoiceSettings variant="mobile" />
        </section>
        {!captureOnly && (
          <>
            <section className="m-set" aria-labelledby="m-set-recall">
              <h2 id="m-set-recall">{t("Semantic Recall")}</h2>
              <SemanticRecallSettings variant="mobile" />
            </section>
            <section className="m-set" aria-labelledby="m-set-evolution">
              <h2 id="m-set-evolution">{t("Thought Evolution")}</h2>
              <EvolutionSettings variant="mobile" onOpenReview={openReview} />
            </section>
          </>
        )}
        <section className="m-set" aria-labelledby="m-set-sync">
          <h2 id="m-set-sync">{t("Sync")}</h2>
          <SyncSettings variant="mobile" />
        </section>
        <section className="m-set" aria-labelledby="m-set-appearance">
          <h2 id="m-set-appearance">{t("Appearance")}</h2>
          <AppearanceSettings />
        </section>
      </div>
    </div>
  );
}
