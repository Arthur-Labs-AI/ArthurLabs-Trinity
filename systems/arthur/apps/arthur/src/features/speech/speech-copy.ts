import type { SpeechFailure } from "@arthur/contracts";
import { msg, lazyMessages } from "../../i18n";

/** What each voice-output failure means to a person. Bounded and fixed: nothing a provider said can appear here. */
export const SPEECH_FAILURE_MESSAGE: Record<SpeechFailure, string> = lazyMessages({
  notConfigured: msg("Listening needs an AI connection. Connect one in Settings → AI & Voice."),
  invalidCredential: msg("The voice service rejected the saved key. Check it in Settings → AI & Voice."),
  unreachable: msg("Couldn’t reach the voice service. Check the connection and try again."),
  unsupported: msg("The voice service doesn’t offer that voice."),
  synthesisFailed: msg("The voice service couldn’t produce speech this time. Try again."),
  playbackFailed: msg("This device couldn’t play the audio."),
  unavailable: msg("This device can’t play speech."),
});
