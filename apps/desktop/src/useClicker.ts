import { useCallback, useEffect, useRef, useState } from "react";
import * as bridge from "./bridge";
import type { AppState, ConfigPatch, ErrorCode, PermissionKind } from "./bridge";
import { newerState } from "./view";

/** Wie lange eine Meldung stehen bleibt. */
export const NOTICE_MS = 4500;
/** Wartezeit, bevor ein Slider-Wert an Rust geht. */
export const SEND_DELAY_MS = 120;

export interface Notice {
  id: number;
  code: ErrorCode;
  context: string | null;
}

/** Werte, die der Nutzer gerade zieht. Sie überdecken den Rust-Stand, bis Rust geantwortet hat. */
export interface Drafts {
  cps?: number;
  randomizer_strength?: number;
}

type DraftKey = keyof Drafts;

export interface Clicker {
  state: AppState | null;
  notice: Notice | null;
  drafts: Drafts;
  setDraft: (key: DraftKey, value: number) => void;
  patch: (patch: ConfigPatch) => void;
  startCapture: () => void;
  cancelCapture: () => void;
  start: () => void;
  stop: () => void;
  selectTarget: () => void;
  checkPermissions: () => void;
  /** Rust hat beim Start keinen Zustand geliefert. */
  failed: boolean;
  retry: () => void;
  openPermissionSettings: (kind: PermissionKind) => void;
}

export function useClicker(): Clicker {
  const [state, setState] = useState<AppState | null>(null);
  const [notice, setNotice] = useState<Notice | null>(null);
  const [drafts, setDrafts] = useState<Drafts>({});
  const [failed, setFailed] = useState(false);
  const pending = useRef<Drafts>({});
  const sendTimer = useRef<number | undefined>(undefined);
  const noticeTimer = useRef<number | undefined>(undefined);
  const noticeId = useRef(0);

  const showNotice = useCallback((code: ErrorCode, context: string | null) => {
    noticeId.current += 1;
    setNotice({ id: noticeId.current, code, context });
    window.clearTimeout(noticeTimer.current);
    noticeTimer.current = window.setTimeout(() => setNotice(null), NOTICE_MS);
  }, []);

  const fail = useCallback(
    (raw: unknown) => {
      const error = bridge.toIpcError(raw);
      showNotice(error.code, error.context);
    },
    [showNotice],
  );

  const accept = useCallback((next: AppState) => {
    setFailed(false);
    setState((current) => newerState(current, next));
  }, []);

  const retry = useCallback(() => {
    bridge
      .getState()
      .then(accept)
      .catch(() => setFailed(true));
  }, [accept]);

  useEffect(() => {
    let cancelled = false;
    let unsubscribe: bridge.Unsubscribe | null = null;
    bridge
      .subscribe({
        onState: accept,
        onCapture: (result) => {
          if (typeof result === "object" && "Rejected" in result) showNotice(result.Rejected, null);
        },
        onError: (error) => showNotice(error.code, error.context),
      })
      .then((stop) => {
        if (cancelled) stop();
        else unsubscribe = stop;
      })
      .catch(fail);
    bridge
      .getState()
      .then((initial) => {
        if (!cancelled) accept(initial);
      })
      .catch(() => {
        if (!cancelled) setFailed(true);
      });
    return () => {
      cancelled = true;
      unsubscribe?.();
    };
  }, [accept, fail, showNotice]);

  useEffect(
    () => () => {
      window.clearTimeout(sendTimer.current);
      window.clearTimeout(noticeTimer.current);
    },
    [],
  );

  const run = useCallback(
    (call: () => Promise<AppState>) => {
      call().then(accept).catch(fail);
    },
    [accept, fail],
  );

  const flush = useCallback(() => {
    const sent = pending.current;
    pending.current = {};
    if (Object.keys(sent).length === 0) return;
    // Entfernt nur Entwürfe, die seither nicht weitergezogen wurden.
    const settle = () =>
      setDrafts((current) => {
        const next: Drafts = {};
        for (const key of ["cps", "randomizer_strength"] as const) {
          const value = current[key];
          if (value !== undefined && value !== sent[key]) next[key] = value;
        }
        return next;
      });
    bridge
      .updateConfig(sent)
      .then((next) => {
        accept(next);
        settle();
      })
      .catch((raw: unknown) => {
        settle();
        fail(raw);
      });
  }, [accept, fail]);

  const setDraft = useCallback(
    (key: DraftKey, value: number) => {
      pending.current = { ...pending.current, [key]: value };
      setDrafts((current) => ({ ...current, [key]: value }));
      window.clearTimeout(sendTimer.current);
      sendTimer.current = window.setTimeout(flush, SEND_DELAY_MS);
    },
    [flush],
  );

  return {
    state,
    notice,
    drafts,
    failed,
    retry,
    setDraft,
    patch: (change) => run(() => bridge.updateConfig(change)),
    startCapture: () => run(bridge.startCapture),
    cancelCapture: () => run(bridge.cancelCapture),
    start: () => run(bridge.start),
    stop: () => run(bridge.stop),
    selectTarget: () => run(bridge.selectTarget),
    checkPermissions: () => run(bridge.checkPermissions),
    openPermissionSettings: (kind) => {
      bridge.openPermissionSettings(kind).catch(fail);
    },
  };
}
