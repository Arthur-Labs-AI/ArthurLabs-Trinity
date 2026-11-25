import type { AiCapability, ProviderTestOutcome } from "@arthur/contracts";
import { msg, lazyMessages } from "../../i18n";

/** What a capability is for, in the words a person uses. */
export const CAPABILITY_LABEL: Record<AiCapability, string> = lazyMessages({
  llm: msg("Organizing and Ask Arthur"),
  stt: msg("Voice Capture"),
  embeddings: msg("Semantic Recall embeddings"),
  tts: msg("Text to speech"),
});

/** What stops working without a credential, and what keeps working. */
export const CAPABILITY_FALLBACK: Record<AiCapability, string> = lazyMessages({
  llm: msg("Captures are still saved as you wrote them, but Arthur can’t organize them or answer questions."),
  stt: msg("Typed Capture still works. Voice Capture is unavailable."),
  embeddings: msg("Recall still finds ideas by the words you used. Semantic Recall is unavailable."),
  tts: msg("Text answers work as usual. Listening is unavailable."),
});

export const OUTCOME_LABEL: Record<ProviderTestOutcome, string> = lazyMessages({
  connected: msg("Connected"),
  invalidCredential: msg("Invalid credential"),
  unreachable: msg("Provider unreachable"),
  unavailable: msg("Capability unavailable"),
  notConfigured: msg("No credential to test"),
});

export const OUTCOME_DETAIL: Record<ProviderTestOutcome, string> = lazyMessages({
  connected: msg("The provider accepted the key and can see the model."),
  invalidCredential: msg("The provider rejected this key. Check it and try again."),
  unreachable: msg("Arthur couldn’t reach the provider. Check the connection and try again."),
  unavailable: msg("The key works, but this account can’t use the model right now."),
  notConfigured: msg("Add a key first."),
});
