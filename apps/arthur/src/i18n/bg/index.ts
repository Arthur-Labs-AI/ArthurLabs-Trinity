import { messages } from "./messages";
import { messages2 } from "./messages-2";
import { cognitiveGraph } from "./cognitive-graph";
import { ui } from "./ui";

/** English text → Bulgarian. One file per area of the app; keys are the exact English strings. */
export const bg: Readonly<Record<string, string>> = {
  ...ui,
  ...messages,
  ...messages2,
  ...cognitiveGraph,
};
