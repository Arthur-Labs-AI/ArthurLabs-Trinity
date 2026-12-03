// Provider-specific presentation for Cognitive Graph analysis: which providers receive which data, what
// the user must set up, and why a run stopped. This is presentation and localization only. UI features
// never name a provider; they ask this module for the message and the typed readiness on `Processing`.
// The English text is the translation key, so the Bulgarian dictionary keeps working unchanged.
import type { Processing } from "@arthur/contracts";
import { translate } from "./index";

const graphPhases: Record<string, string> = {
  queued: "Graph analysis queued.",
  extracting: "Extracting claims…",
  segmenting: "Segmenting ideas into source sentences…",
  reasoning: "Reading idea pairs with the evidence reasoner…",
  embedding: "Generating claim embeddings…",
  discovering: "Finding candidate relationships…",
  classifying: "Classifying with Drex System One…",
  escalating: "Reviewing uncertain classifications with Luna System Two…",
  verifying: "Checking relationship evidence with blinded P4…",
  cancelling: "Stopping after the current safe checkpoint…",
  waiting_to_retry: "Waiting to retry pending sources…",
  updating: "Updating the graph…",
};

export function graphStatusMessage(process: Processing): string {
  if (process.error === "graph_accounting_overrun") {
    return translate("Graph analysis is blocked because provider usage exceeded its reservation.");
  }
  if (process.error === "graph_diagnostic_budget_exhausted") {
    return translate("Graph analysis stopped at its spending limit. Saved relationships are available.");
  }
  if (process.error === "graph_credentials_rejected") {
    if (process.languageProvider === "opencode" && process.embeddingMode === "local") return translate("A graph provider rejected its credentials. Check OpenCode Go and Drex keys in Settings → AI & Voice before resuming.");
    if (process.languageProvider === "opencode") return translate("A graph provider rejected its credentials. Check OpenCode Go, OpenAI and Drex keys in Settings → AI & Voice before resuming.");
    return translate("A graph provider rejected its credentials. Check OpenAI and Drex keys in Settings → AI & Voice before resuming.");
  }
  if (process.error === "graph_opencode_throttled") {
    return translate("OpenCode Go rejected the request. Check the workspace’s usage and model access.");
  }
  if (process.error === "graph_provider_changed") {
    return translate("The text provider changed. Start Connect All again to review the new provider disclosure.");
  }
  if (process.error === "graph_openai_quota") {
    return translate("OpenAI denied the request because of an API quota or spending limit. Check the project’s API billing and limits before running again.");
  }
  if (process.error === "graph_openai_rate_limit") {
    return translate("OpenAI reached its API rate limit. Graph analysis stopped and saved the remaining queue.");
  }
  if (process.error === "graph_openai_throttled") {
    return translate("OpenAI returned HTTP 429. Check the project’s API quota and rate limits before running again.");
  }

  if (process.error === "graph_opencode_quota") return translate("OpenCode Go denied the request because of an account quota or usage limit. The remaining queue is saved.");
  if (process.error === "graph_opencode_rate_limit") return translate("OpenCode Go reached a provider usage or rate limit. The remaining queue is saved.");
  if (process.error === "graph_opencode_request_rejected") return translate("OpenCode Go rejected the model request. Native diagnostics preserve the response category and remaining queue.");
  if (process.error) return translate("Graph analysis failed. Processing details are stored in the native history.");
  if (process.running && process.languageProvider === "opencode" && process.phase === "escalating")
    return translate("Reviewing uncertain classifications with Muse System Two…");
  if (process.running) return translate(graphPhases[process.phase ?? ""] ?? "Graph analysis is running.");
  switch (process.phase) {
    case "interrupted": return translate("The previous analysis was interrupted. Connect All can resume the saved queue.");
    case "completed": return translate("Graph analysis finished.");
    case "cancelled": return translate("Graph analysis cancelled.");
    case "paused": return translate(process.progress && process.progress.dirty_sources === 0
      && process.progress.incomplete_sources > 0
      && process.progress.incomplete_sources === process.progress.review_only_sources
      ? "Analysis finished with suggestions awaiting review."
      : "Graph analysis ended with incomplete sources.");
    default: return translate("Graph processing status is available in the native history.");
  }
}

const money = (microusd: number) => new Intl.NumberFormat("en", {
  minimumFractionDigits: 2,
  maximumFractionDigits: 6,
  useGrouping: false,
}).format(microusd / 1_000_000);

/** Shown when a provider this analysis needs has no saved key. Names exactly the keys that are needed. */
export function graphKeysNeededMessage(process: Pick<Processing, "languageProvider" | "embeddingMode">): string {
  if (process.embeddingMode === "local" && process.languageProvider === "opencode") {
    return translate("Graph analysis with local embeddings needs OpenCode Go and Drex keys in Settings → AI & Voice.");
  }
  return translate(process.languageProvider === "opencode"
    ? "Graph analysis needs OpenCode Go, OpenAI embeddings, and Drex keys in Settings → AI & Voice."
    : "Add OpenAI and Drex keys in Settings → AI & Voice to run graph analysis.");
}

/** The informed-consent disclosure: which providers receive which data, and the spending terms. */
export function graphConsentMessage(process: Processing, authorizedMicrousd: number): string {
  const muse = process.languageProvider === "opencode";
  const amounts = {
    amount: money(authorizedMicrousd),
    batch: money(Math.min(authorizedMicrousd, process.maxBatchMicrousd)),
  };
  if (process.embeddingMode === "local") {
    const recipients = translate(muse
      ? "Analyze eligible ideas? OpenCode Go receives source text and claim context. Meta may train on submitted content and outputs."
      : "Analyze eligible ideas? OpenAI receives source text and claim context for graph reasoning.");
    const embeddings = translate("Embedding generation runs on this computer. Drex receives claim pairs and relevant context.");
    const budget = translate(process.budgetUnlimited
      ? "There is no total monetary ceiling. Arthur records usage and continues until the queue finishes or an error requires attention."
      : "Batches run automatically up to USD {batch} per batch and USD {amount} total.", amounts);
    return [recipients, embeddings, budget].join(" ");
  }
  const unlimited = muse
    ? "Analyze all eligible ideas using Muse Spark 1.3 Contributor through OpenCode Go? OpenCode receives source text and claim context, and Meta may train on submitted content and outputs. OpenAI receives text for embeddings. Drex receives claim pairs and relevant context. This project has no total monetary ceiling. Durable request reservations and usage accounting remain active, and processing continues automatically until the eligible queue finishes or an error requires attention."
    : "Analyze all eligible ideas in this project? OpenAI receives source text and claim context. Drex receives claim pairs and relevant context. This project has no total monetary ceiling. Durable request reservations and usage accounting remain active, and processing continues automatically until the eligible queue finishes or an error requires attention.";
  const limited = muse
    ? "Analyze all eligible ideas using Muse Spark 1.3 Contributor through OpenCode Go? OpenCode receives source text and claim context, and Meta may train on submitted content and outputs. OpenAI receives text for embeddings. Drex receives claim pairs and relevant context. Batches run automatically up to USD {batch} per batch and USD {amount} total."
    : "Analyze all eligible ideas in this project? OpenAI receives source text and claim context. Drex receives claim pairs and relevant context. Processing continues automatically in batches of up to USD {batch}, with a total spending limit of USD {amount}.";
  return translate(process.budgetUnlimited ? unlimited : limited, amounts);
}

/** The Settings → AI & Voice note about Drex and graph analysis: what is sent, to whom, and that consent comes first. */
export function graphAnalysisDisclosureNote(): string {
  return translate("Drex classifies relationships in Cognitive Graph. Find connections also uses the selected text provider and asks for consent before sending source data.");
}

/** What a key for this provider looks like, for the key field's placeholder. */
export function providerKeyPlaceholder(provider: string): string | undefined {
  return provider === "openai" ? translate("sk-…") : undefined;
}

export function graphEmbeddingDisclosure(renewal: boolean): string {
  return renewal
    ? translate("Allowing cloud embeddings on this device lets Arthur send project text to OpenAI to generate embeddings. Requests may incur usage charges.")
    : translate("Arthur sends project text to OpenAI to generate embeddings. This requires an OpenAI API key and internet access, and may incur usage charges.");
}
