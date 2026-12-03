import { useMemo, useState, type ReactNode } from "react";
import type { CognitiveAnswer, CognitiveEvidence } from "@arthur/contracts";
import { ListenButton } from "../speech/ListenButton";
import { AnswerParagraphs, Gaps } from "./AnswerView";
import { indexEvidence, isWeak, orderEvidence, synthesisReason, type EvidenceIndex, type Marker } from "./evidence-model";
import { useT, translate } from "../../i18n";

export interface OutcomeHandlers {
  activeHandle: string | null;
  onMark: (marker: Marker, trigger: HTMLElement) => void;
  onHover: (handle: string | null) => void;
  onRetry: () => void;
}

/** What each outcome says, before any evidence. The three are written and shaped differently on purpose. */
export function OutcomeBody({ answer, handlers, evidence }: { answer: CognitiveAnswer; handlers: OutcomeHandlers; evidence: (entries: CognitiveEvidence[], index: EvidenceIndex, heading: string, open?: boolean) => ReactNode }) {
  const t = useT();
  const index = useMemo(() => indexEvidence(answer.evidence), [answer.evidence]);
  const { cited, other } = useMemo(() => orderEvidence(answer), [answer]);
  const project = answer.scope.projectName;
  const [weakOpen, setWeakOpen] = useState(false);

  if (answer.outcome === "answered" && answer.answer) {
    return (
      <>
        <section className="ans" aria-labelledby="ans-h" data-outcome="answered">
          <h2 id="ans-h">{t("Answer")}</h2>
          <AnswerParagraphs paragraphs={answer.answer.paragraphs} index={index} activeHandle={handlers.activeHandle} onMark={handlers.onMark} onHover={handlers.onHover} />
          <Gaps answer={answer} />
          <ListenButton text={answer.answer.paragraphs.map((paragraph) => paragraph.text).join("\n\n")} />
        </section>
        {cited.length > 0 ? evidence(cited, index, translate("Based on")) : <p className="ans-none">{t("Arthur didn’t attach any evidence to this answer, so treat it with caution.")}</p>}
        {other.length > 0 && evidence(other, index, translate("Also found"), false)}
      </>
    );
  }

  if (answer.outcome === "retrieval_only") {
    const reason = synthesisReason(answer);
    return (
      <>
        <section className="ans notice" aria-labelledby="ans-h" data-outcome="retrieval_only">
          <h2 id="ans-h">{t("Found related knowledge")}</h2>
          <p className="ans-lead">{t("Arthur found relevant knowledge in")} {project}{t(", but couldn’t write a grounded answer from it. What it found is below.")}</p>
          {reason && <p className="ans-why">{reason}</p>}
          <button type="button" className="btn" onClick={handlers.onRetry}>
            {t("Try again")}
          </button>
        </section>
        {evidence(answer.evidence, index, translate("What Arthur found"))}
      </>
    );
  }

  // insufficient_evidence: never a generic error. If the model still wrote what the evidence does say, it is shown, quietly.
  const strong = answer.evidence.filter((entry) => !isWeak(entry));
  const weak = answer.evidence.filter(isWeak);
  return (
    <>
      <section className="ans notice" aria-labelledby="ans-h" data-outcome="insufficient_evidence">
        <h2 id="ans-h">{t("Not enough to answer")}</h2>
        <p className="ans-lead">{t("Arthur couldn’t find enough evidence in")} {project} {t("to answer that reliably.")}</p>
        {answer.answer && answer.answer.paragraphs.length > 0 && (
          <div className="ans-partial">
            <b>{t("What the evidence does say")}</b>
            <AnswerParagraphs paragraphs={answer.answer.paragraphs} index={index} activeHandle={handlers.activeHandle} onMark={handlers.onMark} onHover={handlers.onHover} muted />
            <Gaps answer={answer} />
          </div>
        )}
        {answer.evidence.length === 0 && <p className="ans-hint">{t("Nothing in")} {project} {t("matched. Try the words you used when you captured it, or check that you’re in the right project.")}</p>}
      </section>
      {strong.length > 0 && evidence(strong, index, translate("What Arthur found"))}
      {weak.length > 0 && (
        <section className="evs weak" aria-label={t("Weak matches")}>
          <button type="button" className="ev-link" aria-expanded={weakOpen} onClick={() => setWeakOpen((now) => !now)}>
            {weakOpen ? translate("Hide weak matches") : translate("Inspect weak matches ({length})", { length: weak.length })}
          </button>
          {weakOpen && evidence(weak, index, translate("Weak matches"), true)}
        </section>
      )}
    </>
  );
}
