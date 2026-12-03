import type { CaptureSourceKind } from "@arthur/contracts";
import { Icon, SOURCE_LABELS, SourceIcon } from "./icons";
import { useT, translate } from "../i18n";

/**
 * The margin of a thought: where it came from, how many connections it has, how many revisions.
 * Every row, inspector and node uses this, in this order.
 */
export function Margin({ source, connections, revisions, age, showSource = true }: { source: CaptureSourceKind; connections: number; revisions: number | undefined; age?: string; showSource?: boolean }) {
  const t = useT();
  return (
    <div className="margin">
      {showSource && (
        <span className="src" title={t("Source")}>
          <SourceIcon source={source} />
          {SOURCE_LABELS[source]}
        </span>
      )}
      <span title={t("Connections")} aria-label={`${connections} ${connections === 1 ? translate("connection") : translate("connections")}`}>
        <Icon name="link" small />
        <span className="num">{connections}</span>
      </span>
      {revisions !== undefined && (
        <span title={t("Revisions")} aria-label={`${revisions} ${revisions === 1 ? translate("revision") : translate("revisions")}`}>
          <Icon name="rev" small />
          <span className="num">{t("r")}{revisions}</span>
        </span>
      )}
      {age !== undefined && <span className="when">{age}</span>}
    </div>
  );
}
