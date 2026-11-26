import type { GraphDiagnosticsManualRun } from "@arthur/contracts";
import { translate, msg } from "../../i18n";

/** The generic sentence, used only when nothing more is known (for example a client without diagnostics). */
export const NOTHING_NEW = msg("No new connections found.");

/**
 * What an empty "Find connections" run really was. The button asks the AI model to propose connections among this project's ideas and
 * checks every proposal twice, so "nothing added" has different causes and each one is said plainly instead of one generic sentence.
 */
export function describeEmptyInference(run: GraphDiagnosticsManualRun | null): string {
  if (!run) return translate(NOTHING_NEW);
  switch (run.outcome) {
    case "NO_CANDIDATES":
      return translate("There are not enough ideas in this project to compare yet. Nothing was sent to the AI.");
    case "ALL_REJECTED": {
      const all = run.rejected === run.verified;
      if (run.proposed === 1) {
        return all
          ? translate("Arthur proposed 1 possible connection, but its own checks rejected all of them. Nothing was added.")
          : translate("Arthur proposed 1 possible connection, but its own checks rejected {rejected} of {verified}. Nothing was added.", { rejected: run.rejected, verified: run.verified });
      }
      return all
        ? translate("Arthur proposed {n} possible connections, but its own checks rejected all of them. Nothing was added.", { n: run.proposed })
        : translate("Arthur proposed {n} possible connections, but its own checks rejected {rejected} of {verified}. Nothing was added.", { n: run.proposed, rejected: run.rejected, verified: run.verified });
    }
    case "SUCCESS_NO_NEW_EDGES":
      if (run.proposed > 0 && run.alreadyConnected === run.proposed) {
        return run.proposed === 1
          ? translate("Arthur found 1 possible connection, and it is already connected. Nothing new to add.")
          : translate("Arthur found {n} possible connections, and they are already connected. Nothing new to add.", { n: run.proposed });
      }
      return run.considered === 1
        ? translate("Arthur compared 1 idea and did not find a connection it could support. Nothing was added.")
        : translate("Arthur compared {n} ideas and did not find a connection it could support. Nothing was added.", { n: run.considered });
    default:
      return translate(NOTHING_NEW);
  }
}
