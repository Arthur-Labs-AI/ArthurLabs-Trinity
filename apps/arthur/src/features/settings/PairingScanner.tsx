import { useCallback, useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import type { ArthurClient } from "../../client/arthur-client";
import { Icon } from "../../components/icons";
import { useT } from "../../i18n";
import "./pairing-scanner.css";

type Scanner = NonNullable<ArthurClient["pairingScanner"]>;
type ScanState = "idle" | "permission" | "scanning" | "closing";
type ScanProblem = "permission" | "unavailable" | "invalid" | "timeout";
type Attempt = { started: boolean; cancelled: boolean };

const SCAN_TIMEOUT_MS = 60_000;

export function usePairingScanner(scanner: Scanner | undefined, onCode: (code: string) => void) {
  const [state, setState] = useState<ScanState>("idle");
  const [problem, setProblem] = useState<ScanProblem | null>(null);
  const active = useRef<Attempt | null>(null);

  const stop = useCallback(async (reason?: ScanProblem) => {
    const attempt = active.current;
    if (!scanner || !attempt?.started || attempt.cancelled) return;
    attempt.cancelled = true;
    setState("closing");
    if (reason) setProblem(reason);
    try {
      await scanner.cancel();
    } catch {
      if (active.current === attempt) setProblem("unavailable");
    } finally {
      if (active.current === attempt) {
        active.current = null;
        setState("idle");
      }
    }
  }, [scanner]);

  useEffect(() => () => {
    const attempt = active.current;
    active.current = null;
    if (attempt?.started && !attempt.cancelled) void scanner?.cancel().catch(() => undefined);
  }, [scanner]);

  useEffect(() => {
    if (state !== "scanning") return;
    const timeout = window.setTimeout(() => void stop("timeout"), SCAN_TIMEOUT_MS);
    const onVisibilityChange = () => {
      if (document.hidden) void stop();
    };
    document.addEventListener("visibilitychange", onVisibilityChange);
    return () => {
      window.clearTimeout(timeout);
      document.removeEventListener("visibilitychange", onVisibilityChange);
    };
  }, [state, stop]);

  const start = async () => {
    if (!scanner || active.current) return;
    const attempt: Attempt = { started: false, cancelled: false };
    active.current = attempt;
    setProblem(null);
    setState("permission");
    try {
      const allowed = await scanner.requestPermission();
      if (active.current !== attempt) return;
      if (!allowed) {
        setProblem("permission");
        return;
      }
      if (document.hidden) return;

      attempt.started = true;
      setState("scanning");
      const code = (await scanner.scan()).trim();
      if (active.current !== attempt || attempt.cancelled) return;
      // Reject unrelated QR codes immediately. Joining still verifies the full invitation natively.
      if (/^ARTHUR1:(?:[0-9A-F]{2}){151,227}$/.test(code)) onCode(code);
      else setProblem("invalid");
    } catch {
      if (active.current === attempt && !attempt.cancelled) setProblem("unavailable");
    } finally {
      if (active.current === attempt && !attempt.cancelled) {
        active.current = null;
        setState("idle");
      }
    }
  };

  return { state, problem, start, stop };
}

export function PairingScanFrame({ onClose }: { onClose: () => void }) {
  const t = useT();
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const element = dialog.current;
    if (!element) return;
    const previousFocus = document.activeElement;
    document.body.classList.add("pairing-camera-active");
    if (typeof element.showModal === "function") element.showModal();
    else element.setAttribute("open", "");
    return () => {
      document.body.classList.remove("pairing-camera-active");
      if (typeof element.close === "function") element.close();
      if (previousFocus instanceof HTMLElement) previousFocus.focus();
    };
  }, []);

  return createPortal(
    <dialog
      className="pairing-camera"
      ref={dialog}
      aria-modal="true"
      aria-labelledby="pairing-camera-title"
      aria-describedby="pairing-camera-note"
      onCancel={(event) => {
        event.preventDefault();
        onClose();
      }}
    >
      <header className="pairing-camera-head">
        <h2 id="pairing-camera-title">{t("Scan pairing QR code")}</h2>
        <button type="button" onClick={onClose} aria-label={t("Close scanner")} autoFocus>
          <Icon name="x" />
        </button>
      </header>
      <div className="pairing-camera-window" aria-hidden="true">
        <span className="pairing-camera-corner top-left" />
        <span className="pairing-camera-corner top-right" />
        <span className="pairing-camera-corner bottom-left" />
        <span className="pairing-camera-corner bottom-right" />
        <div className="pairing-camera-sweep" />
      </div>
      <p id="pairing-camera-note">{t("Fit the QR code on your computer inside the frame.")}</p>
    </dialog>,
    document.body,
  );
}
