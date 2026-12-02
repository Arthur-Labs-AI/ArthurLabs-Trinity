import { useMemo, useState } from "react";
import { type KnowledgeObject } from "@arthur/contracts";
import { useNavigation } from "../../app/navigation";
import { Icon, KIND_LABELS, KindGlyph } from "../../components/icons";
import { RelationSwatch } from "../../components/RelationArt";
import { relativeAge } from "../../components/format";
import { useArthurClient } from "../../hooks/use-arthur-client";
import { useGraphState } from "../graph/graph-context";
import { CONNECTION_KINDS, matchesStatus, useConnectionRelations, type ConnectionKind, type ConnectionRelation, type ConnectionStatus } from "../graph/connection-relations";
import { GraphAnalysisConsent, GraphAnalysisState, VerificationFilter, verificationLabel } from "../graph/ConnectionEvidence";
import { RELATION_LABELS, isDirectional, relationVerbFrom } from "../graph/relation-style";
import { useKnowledge } from "../knowledge/knowledge-context";
import { useLineageSummaries } from "../lineage/lineage-summaries";
import { useProjects } from "../projects/projects-context";
import { EdgeSheet } from "./EdgeSheet";
import { SettingsButton } from "./MobileApp";
import { MobileMap, type MapSelection } from "./MobileMap";
import { MobileSheet } from "./MobileSheet";
import { useMobileNav } from "./mobile-nav";
import { useT, translate, msg } from "../../i18n";

type OriginFilter = "all" | "yours" | "arthur";
const ORIGINS: { value: OriginFilter; label: string }[] = [
  { value: "all", label: msg("All") },
  { value: "yours", label: msg("Yours") },
  { value: "arthur", label: msg("Arthur’s") },
];
const matchesOrigin = (relation: ConnectionRelation, filter: OriginFilter): boolean => filter === "all" || (filter === "yours" ? relation.origin === "user" : relation.origin !== "user");

function FilterSheet({ origin, setOrigin, enabled, toggle, reset, onClose }: { origin: OriginFilter; setOrigin: (value: OriginFilter) => void; enabled: ReadonlySet<ConnectionKind>; toggle: (kind: ConnectionKind) => void; reset: () => void; onClose: () => void }) {
  const t = useT();
  return (
    <MobileSheet label={translate("Show connections")} onClose={onClose}>
      <div className="m-sbody">
        <h2>{t("Show connections")}</h2>
        <h3 className="m-sec-t">{t("Made by")}</h3>
        <div className="m-origin-filter" role="group" aria-label={t("Show links by origin")}>
          {ORIGINS.map((option) => (
            <button key={option.value} type="button" className="m-chip txt" aria-pressed={origin === option.value} onClick={() => setOrigin(option.value)}>
              {translate(option.label)}
            </button>
          ))}
        </div>
        <h3 className="m-sec-t">
          {t("Kind")} <span className="m-n">{t("The line shape is the kind. Tap to hide or show.")}</span>
        </h3>
        <ul role="group" aria-label={t("Relation types")}>
          {CONNECTION_KINDS.map((kind) => (
            <li key={kind}>
              <button type="button" className={enabled.has(kind) ? "m-kindrow" : "m-kindrow off"} aria-pressed={enabled.has(kind)} onClick={() => toggle(kind)}>
                <RelationSwatch kind={kind} width={52} />
                <span>
                  <span className="m-rt sans">{RELATION_LABELS[kind]}</span>
                  <span className="m-rv">{isDirectional({ kind }) ? translate("Has a direction") : translate("No direction")}</span>
                </span>
                <span className="m-check" aria-hidden="true">
                  {enabled.has(kind) && <Icon name="check" small />}
                </span>
              </button>
            </li>
          ))}
        </ul>
      </div>
      <div className="m-sbar" data-hold-layout>
        <button type="button" className="m-pbtn" onClick={reset}>
          {t("Show all")}
        </button>
        <button type="button" className="m-pbtn primary" onClick={onClose}>
          {t("Done")}
        </button>
      </div>
    </MobileSheet>
  );
}

export function MobileConnections() {
  const t = useT();
  const { objects, status: knowledgeStatus } = useKnowledge();
  const { status, inferring, processing, notice, error, infer } = useGraphState();
  const { byObject } = useLineageSummaries();
  const index = useConnectionRelations();
  // Phones show connections; they are found and verified on the computer.
  const viewOnly = useArthurClient().kind === "mobile";
  const showAnalysis = !viewOnly && index.eligible && processing !== null;
  const busy = inferring || processing?.running;
  const analysisLabel = index.eligible ? t("Connect All") : t("Find connections");
  const { focusId, focus } = useNavigation();
  const { connectionsView: view, setConnectionsView: setView, openIdea } = useMobileNav();
  const { switchTo } = useProjects();

  const [selection, setSelection] = useState<MapSelection>(focusId && view === "map" ? { type: "node", id: focusId } : null);
  const [openHubs, setOpenHubs] = useState<ReadonlySet<string>>(new Set(focusId ? [focusId] : []));
  const [enabled, setEnabled] = useState<ReadonlySet<ConnectionKind>>(new Set(CONNECTION_KINDS));
  const [verification, setVerification] = useState<ConnectionStatus>("all");
  const [origin, setOrigin] = useState<OriginFilter>("all");
  const [filtering, setFiltering] = useState(false);
  const [edgeSheet, setEdgeSheet] = useState<string | null>(null);
  const [expanded, setExpanded] = useState(false);

  const byId = useMemo(() => new Map(objects.map((object) => [object.id, object])), [objects]);
  // The far ends of cross-project relations are drawn too, marked with their project. Nothing else from other projects is.
  const nodes = useMemo(() => [...objects, ...index.external], [objects, index.external]);
  const externals = useMemo(() => new Map(index.external.map((far) => [far.id, far.projectName])), [index.external]);
  const shown = useMemo(() => index.usable.filter((relation) => enabled.has(relation.kind) && matchesOrigin(relation, origin) && matchesStatus(relation, verification)), [index.usable, enabled, origin, verification]);
  const activeFilters = (enabled.size < CONNECTION_KINDS.length ? 1 : 0) + (origin !== "all" ? 1 : 0);

  const hubs = useMemo(() => {
    const counted = objects
      .map((object) => ({ object, edges: shown.filter((relation) => relation.sourceObjectId === object.id || relation.targetObjectId === object.id) }))
      .filter((entry) => entry.edges.length > 0);
    return counted.sort((a, b) => b.edges.length - a.edges.length || (byObject.get(b.object.id)?.updatedAt ?? b.object.createdAt).localeCompare(byObject.get(a.object.id)?.updatedAt ?? a.object.createdAt));
  }, [objects, shown, byObject]);
  const unconnected = objects.filter((object) => index.countOf(object.id) === 0).length;

  const toggleKind = (kind: ConnectionKind) =>
    setEnabled((current) => {
      const next = new Set(current);
      if (next.has(kind)) next.delete(kind);
      else next.add(kind);
      return next.size === 0 ? new Set(CONNECTION_KINDS) : next;
    });
  const resetFilters = () => {
    setEnabled(new Set(CONNECTION_KINDS));
    setOrigin("all");
  };

  const node: KnowledgeObject | undefined = selection?.type === "node" ? byId.get(selection.id) : undefined;
  const farNode = selection?.type === "node" ? index.externalOf(selection.id) : undefined;
  const select = (next: MapSelection) => {
    setSelection(next);
    setExpanded(false);
    if (next?.type === "node") focus(next.id);
  };

  const relationRow = (relation: ConnectionRelation, viewpointId: string) => {
    const otherId = relation.sourceObjectId === viewpointId ? relation.targetObjectId : relation.sourceObjectId;
    const far = index.externalOf(otherId);
    const other = byId.get(otherId) ?? far;
    if (!other) return null;
    const verb = relationVerbFrom(relation, viewpointId);
    const arrow = isDirectional(relation) ? (relation.sourceObjectId === viewpointId ? "→ " : "← ") : "";
    return (
      <button key={relation.id} type="button" className="m-rel" aria-label={`${other.title}, ${verb}, ${relation.origin === "user" ? "yours" : translate("Arthur's")}`} onClick={() => (view === "map" ? select({ type: "edge", id: relation.id }) : setEdgeSheet(relation.id))}>
        <RelationSwatch kind={relation.kind} />
        <span>
          <span className="m-rt">
            {other.title}
            {far && <span className="m-proj-tag"> {far.projectName} ↗</span>}
          </span>
          <span className="m-rv">
            <span className={relation.origin === "model" ? "m-origin model" : "m-origin"} aria-hidden="true" />
            <b>
              {arrow}
              {verb}
            </b>
            <span> · {relation.cg2 ? verificationLabel(relation.cg2.status) : relation.origin === "user" ? translate("Yours") : translate("Arthur’s")}</span>
          </span>
        </span>
      </button>
    );
  };

  const empty = objects.length === 0 && knowledgeStatus === "ready";
  return (
    <div className="m-conn" data-screen="connections">
      <header className="m-head">
        <div className="m-head-text">
          <h1>{t("Connections")}</h1>
          <p className="m-sub">
            {objects.length} {objects.length === 1 ? translate("idea") : translate("ideas")} · {index.usable.length} {index.usable.length === 1 ? translate("link") : translate("links")}
          </p>
        </div>
        {!viewOnly && <button type="button" className="m-iconbtn" aria-label={analysisLabel} title={t("Asks the model to propose links between your ideas")} onClick={() => void infer()} disabled={busy || objects.length < 2}>
          <Icon name="wand" />
        </button>}
        <SettingsButton />
      </header>
      {!viewOnly && <GraphAnalysisConsent mobile />}
      {!viewOnly && <GraphAnalysisState eligible={index.eligible} />}
      {index.eligible && <VerificationFilter value={verification} choose={(value) => {
        setVerification(value);
        const selected = selection?.type === "edge" ? index.inspect(selection.id) : undefined;
        if (selected && !matchesStatus(selected, value)) setSelection(null);
        setEdgeSheet(null);
      }} />}
      {index.failed && <p role="alert">{t("Could not read Cognitive Graph relationships.")}</p>}
      <div className="m-ctl">
        <div className="m-tog" role="group" aria-label={t("View")}>
          <button type="button" aria-pressed={view === "list"} onClick={() => setView("list")}>
            <Icon name="list" small />
            {t("List")}
          </button>
          <button type="button" aria-pressed={view === "map"} onClick={() => setView("map")}>
            <Icon name="graph" small />
            {t("Map")}
          </button>
        </div>
        <button type="button" className={activeFilters > 0 ? "m-pbtn sm filtered" : "m-pbtn sm"} onClick={() => setFiltering(true)}>
          <Icon name="filter" small />
          {t("Filter")}{activeFilters > 0 ? ` · ${activeFilters}` : ""}
        </button>
      </div>
      <div className="m-live" aria-live="polite">
        {!showAnalysis && inferring && <p role="status">{t("Looking for connections…")}</p>}
        {!showAnalysis && notice && <p role="status">{notice}</p>}
        {!showAnalysis && error && (
          <p role="alert" className="m-note-block err">
            {error}
          </p>
        )}
        {(status === "loading" || knowledgeStatus === "loading") && <p role="status">{t("Loading connections…")}</p>}
      </div>

      {empty ? (
        <div className="m-state">
          <h2>{t("Nothing to connect yet")}</h2>
          <p>{viewOnly ? t("Ideas and connections organized on your computer appear here after syncing.") : t("Capture a thought. Once Arthur has organized it into ideas, they appear here.")}</p>
        </div>
      ) : view === "map" ? (
        <div className="m-mapframe">
          <MobileMap objects={nodes} externals={externals} relations={index.usable} shown={shown} selection={selection} onSelect={select} focusId={focusId} bottomInset={selection ? 150 : 0} />
        </div>
      ) : (
        <div className="m-scroll m-list-scroll" id="m-conn-list">
          {hubs.length === 0 ? (
            <p className="m-footnote">{index.usable.length === 0 ? viewOnly ? translate("No connections yet. Find them on your computer, then sync.") : translate("No connections yet. Use “Find connections”, or open an idea to see what it could link to.") : translate("No connections match this filter.")}</p>
          ) : (
            <ul aria-label={t("Connections")}>
              {hubs.map(({ object, edges }) => {
                const open = openHubs.has(object.id);
                return (
                  <li key={object.id} className="m-hub" data-open={open}>
                    <button
                      type="button"
                      className="m-hub-h"
                      aria-expanded={open}
                      aria-label={`${object.title}, ${edges.length} ${edges.length === 1 ? translate("connection") : translate("connections")}`}
                      onClick={() =>
                        setOpenHubs((current) => {
                          const next = new Set(current);
                          if (next.has(object.id)) next.delete(object.id);
                          else next.add(object.id);
                          return next;
                        })
                      }
                    >
                      <KindGlyph kind={object.kind} />
                      <span className="m-t">{object.title}</span>
                      <span className="m-cnt" aria-hidden="true">
                        {edges.length}
                      </span>
                      <span className="m-chev" aria-hidden="true">
                        <Icon name="chev" small />
                      </span>
                    </button>
                    {open && (
                      <div className="m-hub-b">
                        {edges.map((relation) => relationRow(relation, object.id))}
                        <button type="button" className="m-tlink" onClick={() => openIdea(object.id)}>
                          {t("Open idea")} <Icon name="chev" small />
                        </button>
                      </div>
                    )}
                  </li>
                );
              })}
            </ul>
          )}
          <p className="m-footnote">
            {unconnected > 0 ? (unconnected === 1 ? translate("1 idea has no connections yet.") : translate("{unconnected} ideas have no connections yet.", { unconnected: unconnected })) : translate("Every idea here has at least one connection.")} {t("Each link shows under both of its ideas.")}
          </p>
        </div>
      )}

      {view === "map" && node && !edgeSheet && !filtering && (
        <MobileSheet label={node.title} onClose={() => select(null)} modal={false} aboveTabs>
          <div className="m-peek">
            <div className="m-pm">
              <KindGlyph kind={node.kind} />
              <span className="m-kindname">{KIND_LABELS[node.kind]}</span>
              <span>· {relativeAge(byObject.get(node.id)?.updatedAt ?? node.createdAt)}</span>
            </div>
            <p className="m-pt">{node.title}</p>
            <p className="m-pm">
              {index.countOf(node.id)} {index.countOf(node.id) === 1 ? translate("connection") : translate("connections")} · {byObject.get(node.id)?.revisionCount ?? 1} {(byObject.get(node.id)?.revisionCount ?? 1) === 1 ? translate("revision") : translate("revisions")}
            </p>
            {expanded && <div className="m-peek-list">{index.edgesOf(node.id).map((relation) => relationRow(relation, node.id))}</div>}
            <div className="m-pa">
              <button type="button" className="m-pbtn primary" onClick={() => openIdea(node.id)}>
                {t("Open idea")}
              </button>
              <button type="button" className="m-pbtn" aria-expanded={expanded} onClick={() => setExpanded((now) => !now)} disabled={index.countOf(node.id) === 0}>
                {index.countOf(node.id)} {index.countOf(node.id) === 1 ? translate("connection") : translate("connections")}
                <span className={expanded ? "m-chev open" : "m-chev"}>
                  <Icon name="chev" small />
                </span>
              </button>
            </div>
          </div>
        </MobileSheet>
      )}
      {view === "map" && farNode && !edgeSheet && !filtering && (
        <MobileSheet label={farNode.title} onClose={() => select(null)} modal={false} aboveTabs>
          <div className="m-peek">
            <div className="m-pm">
              <KindGlyph kind={farNode.kind} />
              <span className="m-kindname">{KIND_LABELS[farNode.kind]}</span>
              <span>{t("· In")} {farNode.projectName} ↗</span>
            </div>
            <p className="m-pt">{farNode.title}</p>
            <p className="m-pm">{t("This idea belongs to another project. Only the connection reaches across.")}</p>
            {expanded && <div className="m-peek-list">{index.edgesOf(farNode.id).map((relation) => relationRow(relation, farNode.id))}</div>}
            <div className="m-pa">
              <button type="button" className="m-pbtn primary" onClick={() => void switchTo(farNode.projectId)}>
                {t("Open")} {farNode.projectName}
              </button>
              <button type="button" className="m-pbtn" aria-expanded={expanded} onClick={() => setExpanded((now) => !now)}>
                {index.countOf(farNode.id)} {index.countOf(farNode.id) === 1 ? translate("connection") : translate("connections")}
                <span className={expanded ? "m-chev open" : "m-chev"}>
                  <Icon name="chev" small />
                </span>
              </button>
            </div>
          </div>
        </MobileSheet>
      )}
      {view === "map" && selection?.type === "edge" && !filtering && <EdgeSheet relationId={selection.id} projected={index.inspect(selection.id)} modal={false} onClose={() => select(null)} onOpenIdea={openIdea} />}
      {edgeSheet && <EdgeSheet relationId={edgeSheet} projected={index.inspect(edgeSheet)} modal onClose={() => setEdgeSheet(null)} onOpenIdea={(id) => { setEdgeSheet(null); openIdea(id); }} />}
      {filtering && <FilterSheet origin={origin} setOrigin={setOrigin} enabled={enabled} toggle={toggleKind} reset={resetFilters} onClose={() => setFiltering(false)} />}
    </div>
  );
}
