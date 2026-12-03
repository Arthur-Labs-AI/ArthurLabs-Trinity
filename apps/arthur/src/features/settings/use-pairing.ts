import { useCallback, useEffect, useRef, useState } from "react";
import { translate } from "../../i18n";
import type { PairingView } from "@arthur/contracts";
import { useArthurClient } from "../../hooks/use-arthur-client";

export interface PairingControl {
  view: PairingView;
  /** True while a request is in flight. */
  busy: boolean;
  /** Why the last action failed (safe to show); cleared by the next action. */
  problem: string | null;
  start(): Promise<void>;
  decide(approve: boolean): Promise<void>;
  cancel(): Promise<void>;
}

const POLL_MS = 1000;
const IDLE: PairingView = { state: "idle" };

/**
 * Add-a-device state. It asks the native layer once when the screen opens and then once a second, but only while an
 * invitation is live; nothing here starts anything by itself.
 */
export function usePairing(onPaired?: () => void): PairingControl {
  const client = useArthurClient();
  const [view, setView] = useState<PairingView>(IDLE);
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const notify = useRef(onPaired);
  notify.current = onPaired;
  const last = useRef<PairingView["state"]>("idle");

  const apply = useCallback((next: PairingView) => {
    if (last.current !== "paired" && next.state === "paired") notify.current?.();
    last.current = next.state;
    setView(next);
  }, []);

  const run = useCallback(
    async (work: () => Promise<PairingView>) => {
      setBusy(true);
      setProblem(null);
      try {
        apply(await work());
      } catch (error: unknown) {
        setProblem(translate(error instanceof Error ? error.message : String(error)));
      } finally {
        setBusy(false);
      }
    },
    [apply],
  );

  useEffect(() => {
    let cancelled = false;
    client.getPairingStatus().then(
      (next) => {
        if (!cancelled) apply(next);
      },
      () => undefined,
    );
    return () => {
      cancelled = true;
    };
  }, [client, apply]);

  const live = view.state === "waiting" || view.state === "approval";
  useEffect(() => {
    if (!live) return;
    const timer = setInterval(() => {
      client.getPairingStatus().then(apply, () => undefined);
    }, POLL_MS);
    return () => clearInterval(timer);
  }, [client, live, apply]);

  return {
    view,
    busy,
    problem,
    start: () => run(() => client.startPairing()),
    decide: (approve) => run(() => client.decidePairing(approve)),
    cancel: () => run(() => client.cancelPairing()),
  };
}
