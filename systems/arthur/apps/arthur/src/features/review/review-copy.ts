import type { ProposalChange, ProposalState, UnresolvedClaim } from "@arthur/contracts";
import { lazyMessages, translate, msg } from "../../i18n";

/** Plain-language reasons a note was held for a decision. Keys are the stable codes the native layer records. */
const REASONS: Record<string, string> = {
  review_required: msg("Arthur never changes an idea on its own. You decide."),
  ambiguous_target: msg("More than one of your ideas could be the one this note belongs to."),
  runs_disagree: msg("Arthur wasn't sure which idea this note belongs to."),
  weak_evidence: msg("Arthur wasn't sure this note is about the same thing as the idea."),
  fundamental_reframing: msg("This note seems to change what the idea is about, so Arthur did not write a new version."),
  reframing_signal: msg("This note seems to change what the idea is about, so Arthur did not write a new version."),
  subtask_of_target: msg("This looks like a step toward an idea, not a change to it."),
  supersession_not_explicit: msg("The note doesn't say it replaces the earlier choice."),
  not_a_prior_decision: msg("The idea isn't a decision, so there is nothing to replace."),
  referent_unresolved: msg("The note doesn't say what it refers to."),
  user_owned_revision: msg("You edited this idea yourself, so Arthur asks before changing it."),
  inbox_requires_confirmation: msg("Ideas in the Inbox are always confirmed by you."),
  incompatible_kind: msg("The note and the idea are different kinds of thing."),
  conflicting_claims: msg("Two notes from the same capture pointed at one idea."),
  stale_target: msg("The idea changed while Arthur was working on it, so nothing was written."),
  invalid_draft: msg("Arthur's suggested text did not pass its checks, so it was not kept."),
  draft_bad_reference: msg("Arthur's suggested text did not pass its checks, so it was not kept."),
  draft_unsupported_fact: msg("Arthur's suggested text added something your notes don't say, so it was not kept."),
  draft_omits_fact: msg("Arthur's suggested text dropped something your idea says, so it was not kept."),
  draft_scope_change: msg("Arthur's suggested text changed what the idea claims, so it was not kept."),
  verifier_veto: msg("Arthur's own check rejected the suggested text, so it was not kept."),
  verifier_unavailable: msg("Arthur couldn't check a suggestion this time, so none was kept."),
  synthesis_unavailable: msg("Arthur couldn't write a suggestion this time."),
  evolution_withdrawn: msg("A permission was turned off while Arthur was working, so nothing was kept."),
  classifier_failed: msg("Arthur couldn't reach the service that matches notes to ideas."),
};

/** The distinct, readable reasons for a note. `review_required` is the generic one and is dropped when a specific reason exists. */
export function reasonLines(reasons: readonly string[]): string[] {
  const lines = new Set<string>();
  const specific = reasons.filter((reason) => reason !== "review_required");
  for (const reason of specific.length > 0 ? specific : reasons) lines.add(translate(REASONS[reason] ?? msg("This needs your decision.")));
  return [...lines];
}

export const CHANGE_LABELS: Record<ProposalChange, string> = lazyMessages({
  additive: msg("Suggested addition"),
  correction: msg("Suggested correction"),
  replacement: msg("Suggested replacement"),
});

export const STATE_LABELS: Record<ProposalState, string> = lazyMessages({
  open: msg("Waiting for you"),
  deferred: msg("Later"),
  approved: msg("Approved"),
  rejected: msg("Dismissed"),
  separated: msg("Kept as its own idea"),
  superseded: msg("Resolved another way"),
});

/** The model names come from the native record of how the suggestion was made; none is written here. */
export const verificationWarning = (model: string): string =>
  translate("Checked by the same AI model family that wrote it ({model}). That is a self-check, not an independent review, and it can miss the same mistakes. Read it before you approve.", { model: model });

export const modelLabel = (model: string): string => translate("Written by {model}", { model: model });

/** A short excerpt of a note for a list row (code points, so Bulgarian and emoji are never cut in half). */
export function excerpt(text: string, max = 120): string {
  const chars = [...text.replace(/\s+/g, " ").trim()];
  return chars.length > max ? `${chars.slice(0, max).join("")}…` : chars.join("");
}

export function waitingTitle(entry: UnresolvedClaim): string {
  return entry.claim.title;
}
