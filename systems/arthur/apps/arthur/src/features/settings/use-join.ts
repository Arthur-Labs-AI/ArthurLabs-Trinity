import { useCallback, useEffect, useRef, useState } from "react";
import type { JoinView } from "@arthur/contracts";
import { useArthurClient } from "../../hooks/use-arthur-client";

export interface JoinControl {
  view: JoinView;
  /** True while a request is in flight. */
  busy: boolean;
  /** Why the last action failed (safe to show); cleared by the next action. */
  problem: string | null;
  join(code: string, name: string): Promise<void>;
  cancel(): Promise<void>;
}

const POLL_MS = 1000;
const IDLE: JoinView = { state: "idle" };

/**
 * Joining another device's group. It asks the native layer once when the screen opens and then once a second, but only while a
 * request is in progress; nothing here starts anything by itself.
 */
export function useJoin(onPaired?: () => void): JoinControl {
  const client = useArthurClient();
  const [view, setView] = useState<JoinView>(IDLE);
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const notify = useRef(onPaired);
  notify.current = onPaired;
  const last = useRef<JoinView["state"]>("idle");

  const apply = useCallback((next: JoinView) => {
    if (last.current !== "paired" && next.state === "paired") notify.current?.();
    last.current = next.state;
    setView(next);
  }, []);

  const run = useCallback(
    async (work: () => Promise<JoinView>) => {
      setBusy(true);
      setProblem(null);
      try {
        apply(await work());
      } catch (error: unknown) {
        setProblem(error instanceof Error ? error.message : String(error));
      } finally {
        setBusy(false);
      }
    },
    [apply],
  );

  useEffect(() => {
    let cancelled = false;
    client.getJoinStatus().then(
      (next) => {
        if (!cancelled) apply(next);
      },
      () => undefined,
    );
    return () => {
      cancelled = true;
    };
  }, [client, apply]);

  const live = view.state === "connecting";
  useEffect(() => {
    if (!live) return;
    const timer = setInterval(() => {
      client.getJoinStatus().then(apply, () => undefined);
    }, POLL_MS);
    return () => clearInterval(timer);
  }, [client, live, apply]);

  return {
    view,
    busy,
    problem,
    join: (code, name) => run(() => client.joinPairing(code, name)),
    cancel: () => run(() => client.cancelJoin()),
  };
}
