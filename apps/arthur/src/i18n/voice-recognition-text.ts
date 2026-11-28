import { lazyMessages, msg } from "./index";

export const voiceRecognitionText = lazyMessages({
  cloudDisclosure: msg("Speech is transcribed by a cloud speech service. The recording is sent to OpenAI and may be kept on your device for up to 15 minutes for retry."),
  localDisclosure: msg("Whisper Base runs on this device in the app language. One 60 MB download covers Bulgarian and English."),
  localUnavailable: msg("Whisper is unavailable on this device."),
  modelProgress: msg("Whisper model download"),
  offlineLabel: msg("Offline (Whisper)"),
  authorizeCloud: msg("Allow OpenAI transcription"),
  bundledDisclosure: msg("The included Whisper Base model transcribes Bulgarian and English on this device."),
  bundledUnavailable: msg("Reinstall Arthur Studio to restore the bundled Whisper model."),
  bundledReady: msg("The included model is ready."),
});
