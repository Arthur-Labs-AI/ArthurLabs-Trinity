import { useMemo, useState, type FormEvent } from "react";
import { RELATION_KINDS, isRelationKind, isSymmetricRelationKind, type CognitiveRelationKind, type KnowledgeObject } from "@arthur/contracts";
import { useNavigation } from "../../app/navigation";
import { Icon, KIND_LABELS, KindGlyph } from "../../components/icons";
import { RelationSwatch } from "../../components/RelationArt";
import { formatMoment } from "../../components/format";
import { useKnowledge } from "../knowledge/knowledge-context";
import { useLineageSummaries } from "../lineage/lineage-summaries";
import { useProjects } from "../projects/projects-context";
import { GraphCanvas, type Selection } from "./GraphCanvas";
import { useGraphState } from "./graph-context";
import { CONNECTION_KINDS, matchesStatus, tierOf, useConnectionRelations, type ConnectionKind, type ConnectionRelation, type ConnectionStatus } from "./connection-relations";
import { Cg25Evidence, ConnectionEvidence, GraphAnalysisConsent, GraphAnalysisState, RelatedEvidence, TierFilter, VerificationFilter, tierLabel, verificationLabel } from "./ConnectionEvidence";
import { ORIGIN_LABELS, RELATION_LABELS, RELATION_MEANINGS, relationVerbFrom } from "./relation-style";
import "./connections.css";
import { useT, translate, msg } from "../../i18n";

type OriginFilter = "all" | "yours" | "arthur";
const ORIGIN_FILTERS: { value: OriginFilter; label: string }[] = [
  { value: "all", label: msg("All links") },
  { value: "yours", label: msg("Yours") },
  { value: "arthur", label: msg("Arthur's") },
];

const matchesOrigin = (relation: ConnectionRelation, filter: OriginFilter): boolean => filter === "all" || (filter === "yours" ? relation.origin === "user" : relation.origin !== "user");

function OriginDot({ relation }: { relation: ConnectionRelation }) {
  return <span className={relation.origin === "model" ? "origin model" : "origin"} aria-hidden="true" />;
}

/** Create a connection FROM the selected idea: "<this idea> <relation> <other idea>". */
function ConnectForm({ from, others, creating, onCreate }: { from: KnowledgeObject; others: KnowledgeObject[]; creating: boolean; onCreate: (kind: CognitiveRelationKind, targetId: string) => Promise<boolean> }) {
  const t = useT();
  const [kind, setKind] = useState<CognitiveRelationKind>("related_to");
  const [target, setTarget] = useState("");
  const targetId = others.some((o) => o.id === target) ? target : (others[0]?.id ?? "");

  async function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (targetId === "" || creating) return;
    await onCreate(kind, targetId);
  }

  return (
    <form className="form" aria-label={t("Add a connection")} onSubmit={handleSubmit}>
      <p className="note">
        <span className="serif" style={{ color: "var(--ink)" }}>
          {from.title}
        </span>
      </p>
      <label className="field">
        {t("Relation")}
        <select
          value={kind}
          onChange={(event) => {
            if (isRelationKind(event.target.value)) setKind(event.target.value);
          }}
        >
          {RELATION_KINDS.map((option) => (
            <option key={option} value={option}>
              {RELATION_LABELS[option]}
            </option>
          ))}
        </select>
      </label>
      <label className="field">
        {t("To")}
        <select value={targetId} onChange={(event) => setTarget(event.target.value)}>
          {others.map((object) => (
            <option key={object.id} value={object.id}>
              {object.title}
            </option>
          ))}
        </select>
      </label>
      <p className="note">{RELATION_MEANINGS[kind]}</p>
      <div className="row-actions">
        <button type="submit" className="btn" disabled={targetId === "" || creating}>
          {creating ? translate("Saving…") : translate("Add connection")}
        </button>
      </div>
    </form>
  );
}

export function ConnectionsScreen() {
  const t = useT();
  const { objects, status: knowledgeStatus } = useKnowledge();
  const { status, inferring, creating, processing, notice, error, refresh, infer, create } = useGraphState();
  const { byObject } = useLineageSummaries();
  const index = useConnectionRelations();
  const showAnalysis = index.eligible && processing !== null;
  const busy = inferring || processing?.running;
  const analysisLabel = index.eligible ? t("Connect All") : t("Find connections");
  const { focusId, focus, go } = useNavigation();
  const { switchTo, active } = useProjects();

  const [selection, setSelection] = useState<Selection>(focusId ? { type: "node", id: focusId } : null);
  const [view, setView] = useState<"map" | "list">("map");
  const [enabled, setEnabled] = useState<ReadonlySet<ConnectionKind>>(new Set(CONNECTION_KINDS));
  const [verification, setVerification] = useState<ConnectionStatus>("all");
  const [origin, setOrigin] = useState<OriginFilter>("all");

  const byId = useMemo(() => new Map(objects.map((object) => [object.id, object])), [objects]);
  // The far ends of cross-project relations are drawn too, marked with their project. Nothing else from other projects is.
  const nodes = useMemo(() => [...objects, ...index.external], [objects, index.external]);
  const externals = useMemo(() => new Map(index.external.map((far) => [far.id, far.projectName])), [index.external]);
  const titleOf = (id: string): string => byId.get(id)?.title ?? index.externalOf(id)?.title ?? translate("(unknown idea)");
  /** A title, followed by "Nexus ↗" when it belongs to another project. */
  const named = (id: string) => {
    const far = index.externalOf(id);
    return far ? (
      <>
        {far.title}
        <span className="proj-tag"> {far.projectName} ↗</span>
      </>
    ) : (
      titleOf(id)
    );
  };
  const shown = useMemo(() => index.usable.filter((relation) => enabled.has(relation.kind) && matchesOrigin(relation, origin) && matchesStatus(relation, verification)), [index.usable, enabled, origin, verification]);

  const select = (next: Selection) => {
    setSelection(next);
    if (next?.type === "node") focus(next.id);
  };

  const node = selection?.type === "node" ? byId.get(selection.id) : undefined;
  const farNode = selection?.type === "node" ? index.externalOf(selection.id) : undefined;
  const edge = selection?.type === "edge" ? index.inspect(selection.id) : undefined;

  const toggleKind = (kind: ConnectionKind) =>
    setEnabled((current) => {
      const next = new Set(current);
      if (next.has(kind)) next.delete(kind);
      else next.add(kind);
      return next;
    });

  return (
    <div className="conn">
      <section className="stage" aria-label={t("Connections")}>
        <div className="page-head">
          <div>
            <h1>{t("Connections")}</h1>
            <p>
              {objects.length} {objects.length === 1 ? translate("idea") : translate("ideas")}, {index.usable.length} {index.usable.length === 1 ? translate("link") : translate("links")}
            </p>
          </div>
          <span className="spacer" />
          <div className="view-toggle" role="group" aria-label={t("View")}>
            <button type="button" className="btn" aria-pressed={view === "map"} onClick={() => setView("map")}>
              <Icon name="graph" small />
              {t("Map")}
            </button>
            <button type="button" className="btn ghost" aria-pressed={view === "list"} onClick={() => setView("list")}>
              <Icon name="list" small />
              {t("List")}
            </button>
          </div>
          <button type="button" className="btn" onClick={() => void infer()} disabled={busy || objects.length < 2} title={t("Asks the model to propose links between your ideas")}>
            <Icon name="wand" small />
            {busy && !showAnalysis ? t("Finding…") : analysisLabel}
          </button>
          <button type="button" className="btn ghost" onClick={() => { index.refresh(); void refresh(); }} disabled={inferring}>
            {t("Refresh")}
          </button>
        </div>

        <div className="connections-feedback" aria-live="polite">
          {!showAnalysis && inferring && <p role="status">{t("Looking for connections…")}</p>}
          {!showAnalysis && notice && <p role="status">{notice}</p>}
          {!showAnalysis && error && (
            <p role="alert" className="alert">
              {error}
            </p>
          )}
          {(status === "loading" || knowledgeStatus === "loading") && <p role="status">{t("Loading connections…")}</p>}
        </div>

        <GraphAnalysisConsent />
        <GraphAnalysisState eligible={index.eligible} />
        {index.eligible && (index.tiered
          ? <TierFilter value={verification} counts={index.tierCounts} choose={(value) => { setVerification(value); if (edge && !matchesStatus(edge, value)) setSelection(null); }} />
          : <VerificationFilter value={verification} choose={(value) => { setVerification(value); if (edge && !matchesStatus(edge, value)) setSelection(null); }} />)}
        {index.failed && <p role="alert">{t("Could not read Cognitive Graph relationships.")}</p>}

        {objects.length === 0 && knowledgeStatus === "ready" ? (
          <div className="state">
            <h2>{t("Nothing to connect yet")}</h2>
            <p>{t("Capture a thought. Once Arthur has organized it into ideas, they appear here as a map.")}</p>
          </div>
        ) : view === "map" ? (
          <div className="canvas" onClick={() => setSelection(null)}>
            <div className="seg flat origin-filter" role="group" aria-label={t("Show links by origin")} onClick={(event) => event.stopPropagation()}>
              {ORIGIN_FILTERS.map((option) => (
                <button key={option.value} type="button" aria-pressed={origin === option.value} onClick={() => setOrigin(option.value)}>
                  {translate(option.label)}
                </button>
              ))}
            </div>
            <div className="graph-frame">
              <GraphCanvas objects={nodes} externals={externals} relations={index.usable} selection={selection} onSelect={select} enabledKinds={enabled} isShown={(relation) => matchesOrigin(relation, origin) && matchesStatus(relation, verification)} />
            </div>
            <div className="legend" role="group" aria-label={t("Relation types")} onClick={(event) => event.stopPropagation()}>
              {(index.eligible ? CONNECTION_KINDS : RELATION_KINDS).map((kind) => (
                <button key={kind} type="button" aria-pressed={enabled.has(kind)} onClick={() => toggleKind(kind)}>
                  <RelationSwatch kind={kind} />
                  <span>{RELATION_LABELS[kind]}</span>
                </button>
              ))}
            </div>
          </div>
        ) : (
          <div className="listview">
            <div className="seg flat" role="group" aria-label={t("Show links by origin")} style={{ marginBottom: 8 }}>
              {ORIGIN_FILTERS.map((option) => (
                <button key={option.value} type="button" aria-pressed={origin === option.value} onClick={() => setOrigin(option.value)}>
                  {translate(option.label)}
                </button>
              ))}
            </div>
            {shown.length === 0 ? (
              <p className="note">{index.usable.length > 0
                ? t("No connections match this filter.")
                : t("No connections yet. Use “Find connections”, or select an idea and add one yourself.")}</p>
            ) : (
              <ul aria-label={t("Connections")}>
                {shown.map((relation) => (
                  <li key={relation.id}>
                    <button type="button" className="rel" style={{ gridTemplateColumns: "34px minmax(0, 1fr) auto" }} aria-pressed={selection?.type === "edge" && selection.id === relation.id} onClick={() => select({ type: "edge", id: relation.id })}>
                      <RelationSwatch kind={relation.kind} />
                      <span className="rt">
                        {named(relation.sourceObjectId)} <em style={{ color: `var(--rel-${relation.kind})` }}>{RELATION_LABELS[relation.kind]}</em> {named(relation.targetObjectId)}
                      </span>
                      <span className="rv" title={ORIGIN_LABELS[relation.origin]}>
                        <OriginDot relation={relation} />
                        {tierOf(relation) ? tierLabel(tierOf(relation)!) : relation.cg2 ? verificationLabel(relation.cg2.status) : ORIGIN_LABELS[relation.origin]}
                      </span>
                    </button>
                  </li>
                ))}
              </ul>
            )}
            {verification === "all" && index.deferred.length > 0 && <details>
              <summary>{t("Deferred proposals")} ({index.deferred.length})</summary>
              <p className="note">{t("These proposals are not graph links. Open one to inspect why verification did not complete.")}</p>
              <ul aria-label={t("Deferred proposals")}>
                {index.deferred.filter((relation) => enabled.has(relation.kind) && matchesOrigin(relation, origin)).map((relation) => <li key={relation.id}>
                  <button type="button" className="rel" style={{ gridTemplateColumns: "minmax(0, 1fr)" }} aria-pressed={selection?.type === "edge" && selection.id === relation.id} onClick={() => select({ type: "edge", id: relation.id })}>
                    <span className="rt">{t("Deferred")}: {named(relation.sourceObjectId)} {RELATION_LABELS[relation.kind]} {named(relation.targetObjectId)}</span>
                  </button>
                </li>)}
              </ul>
            </details>}
          </div>
        )}
      </section>

      <aside className="inspector" aria-label={t("Connection details")}>
        {edge ? (
          <>
            <div className="insp-head">
              <div className="meta">
                <span className="kindname">{edge.cg2?.status === "deferred" ? t("Deferred proposal") : edge.related ? t("Related ideas") : edge.cg25 ? tierLabel(edge.cg25.tier) : t("Connection")}</span>
                <span aria-hidden="true">·</span>
                <span>{(edge.kind !== "supports" && isSymmetricRelationKind(edge.kind)) ? translate("No direction") : translate("Directional")}</span>
              </div>
              <h2 style={{ fontSize: 23 }}>
                {named(edge.sourceObjectId)} <em style={{ color: `var(--rel-${edge.kind})` }}>{RELATION_LABELS[edge.kind]}</em> {named(edge.targetObjectId)}
              </h2>
            </div>
            <section className="sec" style={{ marginTop: 22 }} aria-label={t("Ends")}>
              <div className="edge-hero">
                {[edge.sourceObjectId, edge.targetObjectId].map((id, position) => {
                  const object = byId.get(id) ?? index.externalOf(id);
                  return (
                    <div key={id}>
                      {position === 1 && (
                        <div className="edge-mid">
                          <RelationSwatch kind={edge.kind} width={44} />
                          <b>{RELATION_LABELS[edge.kind]}</b>
                        </div>
                      )}
                      <button type="button" className="edge-end" onClick={() => select({ type: "node", id })}>
                        {object && <KindGlyph kind={object.kind} />}
                        {named(id)}
                      </button>
                    </div>
                  );
                })}
              </div>
            </section>
            <section className="sec" aria-labelledby="means-heading">
              <div className="sec-h">
                <h3 id="means-heading">{t("What this means")}</h3>
              </div>
              <p className="note">{edge.cg2?.status === "deferred" ? t("This relationship was proposed but has not passed verification.") : edge.related ? t("These ideas are similar in meaning. No relationship type has been proposed.") : RELATION_MEANINGS[edge.kind]}</p>
            </section>
            <section className="sec" aria-labelledby="origin-heading">
              <div className="sec-h">
                <h3 id="origin-heading">{t("Origin")}</h3>
              </div>
              {edge.cg25 && active ? <Cg25Evidence edge={edge.cg25} projectId={active.id} decided={() => { index.refresh(); setSelection(null); }} />
                : edge.related ? <RelatedEvidence edge={edge.related} />
                : edge.cg2 && active ? <ConnectionEvidence edge={edge.cg2} projectId={active.id} /> : <dl className="kv">
                <dt>{t("Created by")}</dt>
                <dd>
                  <OriginDot relation={edge} />
                  {ORIGIN_LABELS[edge.origin]}
                </dd>
                <dt>{t("Created")}</dt>
                <dd>
                  <time dateTime={edge.createdAt}>{formatMoment(edge.createdAt)}</time>
                </dd>
                <dt>{t("Direction")}</dt>
                <dd>{(edge.kind !== "supports" && isSymmetricRelationKind(edge.kind)) ? translate("{p0} ↔ {p1} (no direction)", { p0: titleOf(edge.sourceObjectId), p1: titleOf(edge.targetObjectId) }) : `${titleOf(edge.sourceObjectId)} → ${titleOf(edge.targetObjectId)}`}</dd>
              </dl>}
              {!edge.cg2 && !edge.cg25 && edge.origin === "model" && <p className="note" style={{ marginTop: 12 }}>{t("Arthur proposed this link and checked it twice before saving it. Nothing here changes your ideas.")}</p>}
            </section>
          </>
        ) : node ? (
          <>
            <div className="insp-head">
              <div className="meta" style={{ ["--c" as string]: `var(--kind-${node.kind})` }}>
                <KindGlyph kind={node.kind} />
                <span className="kindname">{KIND_LABELS[node.kind]}</span>
              </div>
              <h2>{node.title}</h2>
            </div>
            <p className="insp-body clamp">{node.body}</p>
            <div className="insp-actions">
              <button type="button" className="btn" onClick={() => go("ideas", node.id)}>
                {t("Open idea")} <Icon name="arrow" small />
              </button>
              <button type="button" className="btn ghost" onClick={() => go("evolution", node.id)}>
                <Icon name="rev" small />
                {byObject.get(node.id)?.revisionCount ?? 1} {(byObject.get(node.id)?.revisionCount ?? 1) === 1 ? translate("revision") : translate("revisions")}
              </button>
            </div>
            <section className="sec" style={{ marginTop: 22 }} aria-labelledby="node-connections-heading">
              <div className="sec-h">
                <h3 id="node-connections-heading">{t("Connections")}</h3>
                <span className="n">{index.countOf(node.id)}</span>
                <button type="button" className="link" onClick={() => void infer([node.id])} disabled={inferring || objects.length < 2}>
                  {t("Find for this idea")}
                </button>
              </div>
              {index.countOf(node.id) === 0 && <p className="note">{t("No connections yet.")}</p>}
              {CONNECTION_KINDS.map((kind) => {
                const mine = index.edgesOf(node.id).filter((relation) => relation.kind === kind);
                if (mine.length === 0) return null;
                return (
                  <div key={kind}>
                    <div className="group-h">
                      <RelationSwatch kind={kind} />
                      <span>{RELATION_LABELS[kind]}</span>
                    </div>
                    {mine.map((relation) => {
                      const otherId = relation.sourceObjectId === node.id ? relation.targetObjectId : relation.sourceObjectId;
                      const far = index.externalOf(otherId);
                      const other = byId.get(otherId) ?? far;
                      if (!other) return null;
                      return (
                        <button key={relation.id} type="button" className="rel" style={{ gridTemplateColumns: "22px minmax(0, 1fr) auto" }} onClick={() => select({ type: "edge", id: relation.id })} aria-label={`${other.title}, ${relationVerbFrom(relation, node.id)}`}>
                          <KindGlyph kind={other.kind} />
                          <span className="rt">
                            {other.title}
                            {far && <span className="proj-tag"> {far.projectName} ↗</span>}
                          </span>
                          <span className="rv" title={ORIGIN_LABELS[relation.origin]}>
                            <OriginDot relation={relation} />
                            {relationVerbFrom(relation, node.id)}
                          </span>
                        </button>
                      );
                    })}
                  </div>
                );
              })}
            </section>
            {objects.length >= 2 && (
              <section className="sec" aria-labelledby="add-heading">
                <div className="sec-h">
                  <h3 id="add-heading">{t("Add a connection")}</h3>
                </div>
                <ConnectForm key={node.id} from={node} others={objects.filter((object) => object.id !== node.id)} creating={creating} onCreate={(kind, targetId) => create({ kind, sourceObjectId: node.id, targetObjectId: targetId })} />
              </section>
            )}
          </>
        ) : farNode ? (
          <>
            <div className="insp-head">
              <div className="meta" style={{ ["--c" as string]: `var(--kind-${farNode.kind})` }}>
                <KindGlyph kind={farNode.kind} />
                <span className="kindname">{KIND_LABELS[farNode.kind]}</span>
                <span aria-hidden="true">·</span>
                <span>{t("In")} {farNode.projectName} ↗</span>
              </div>
              <h2>{farNode.title}</h2>
            </div>
            <p className="note" style={{ padding: "12px 26px 0" }}>
              {t("This idea belongs to another project")}{active ? translate(", not {name}", { name: active.name }) : ""}{t(". Only the connection reaches across.")}
            </p>
            <div className="insp-actions">
              <button type="button" className="btn" onClick={() => void switchTo(farNode.projectId)}>
                {t("Open")} {farNode.projectName} <Icon name="arrow" small />
              </button>
            </div>
            <section className="sec" style={{ marginTop: 22 }} aria-labelledby="far-connections-heading">
              <div className="sec-h">
                <h3 id="far-connections-heading">{t("Connections here")}</h3>
                <span className="n">{index.countOf(farNode.id)}</span>
              </div>
              {index.edgesOf(farNode.id).map((relation) => {
                const mineId = relation.sourceObjectId === farNode.id ? relation.targetObjectId : relation.sourceObjectId;
                return (
                  <button key={relation.id} type="button" className="rel" style={{ gridTemplateColumns: "22px minmax(0, 1fr) auto" }} onClick={() => select({ type: "edge", id: relation.id })} aria-label={`${titleOf(mineId)}, ${relationVerbFrom(relation, farNode.id)}`}>
                    <RelationSwatch kind={relation.kind} />
                    <span className="rt">{titleOf(mineId)}</span>
                    <span className="rv" title={ORIGIN_LABELS[relation.origin]}>
                      <OriginDot relation={relation} />
                      {relationVerbFrom(relation, farNode.id)}
                    </span>
                  </button>
                );
              })}
            </section>
          </>
        ) : (
          <div className="state">
            <h2>{t("Pick something on the map")}</h2>
            <p>{t("Select an idea to see what it connects to, or a line to see how and why two ideas are linked.")}</p>
          </div>
        )}
      </aside>
    </div>
  );
}
