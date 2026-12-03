import { lazyMessages, msg } from "./index";

export const PROVIDER_SETTINGS_COPY = lazyMessages({
  textChoice: msg("Choose OpenAI or OpenCode Go for organizing captures and Ask Arthur. One key is enough."),
  voiceAndEmbeddings: msg("OpenAI also provides cloud voice and embeddings. These features need an OpenAI key when you use OpenCode Go for text generation."),
  removeVoiceAndEmbeddings: msg("This also removes access to OpenAI voice and embeddings."),
});
