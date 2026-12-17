// Reine Funktionen: Zustand von Rust -> Anzeige. Alle Grenzen kommen aus state.limits.

import type { AppState, Limits, PermissionKind } from "./bridge";
import { format, stopDetail, type Texts } from "./i18n";
import type { Language } from "./language";

export type Tone = "ready" | "active" | "stopped" | "warning" | "error" | "busy";

export interface StatusView {
  /** Ändert sich mit jedem Statuswechsel und löst die Animation aus. */
  key: string;
  label: string;
  detail: string | null;
  tone: Tone;
}

export function statusView(state: AppState, t: Texts): StatusView {
  const { phase, block, last_stop, platform } = state;
  if (phase === "Running") return { key: "running", label: t.statusActive, detail: null, tone: "active" };
  if (phase === "Capturing") return { key: "capturing", label: t.statusCapturing, detail: null, tone: "busy" };
  if (phase === "Blocked") {
    if (block === "Permission") {
      return { key: "blocked-permission", label: t.statusPermission, detail: null, tone: "error" };
    }
    if (platform !== "windows") {
      return { key: "unsupported", label: t.statusUnsupported, detail: null, tone: "error" };
    }
    return { key: "blocked-hook", label: t.statusHook, detail: null, tone: "error" };
  }
  if (state.selecting_target) {
    return { key: "selecting", label: t.statusSelecting, detail: t.statusSelectingDetail, tone: "busy" };
  }
  if (last_stop !== null) {
    const detail = stopDetail(t, last_stop);
    const tone: Tone =
      last_stop === "User" || last_stop === "Hotkey"
        ? "stopped"
        : last_stop === "FocusLost"
          ? "warning"
          : "error";
    return { key: `stopped-${last_stop}`, label: t.statusStopped, detail, tone };
  }
  if (state.settings_error) {
    return { key: "ready-settings", label: t.statusReady, detail: t.statusSettingsReset, tone: "warning" };
  }
  return { key: "ready", label: t.statusReady, detail: null, tone: "ready" };
}

// ---- CPS ----

function decimalsOf(step: number): number {
  for (let digits = 0; digits < 4; digits += 1) {
    if (Math.abs(step * 10 ** digits - Math.round(step * 10 ** digits)) < 1e-9) return digits;
  }
  return 3;
}

function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}

/** Rundet auf den Schritt (0,1) und klemmt auf die Grenzen. Nicht endliche Werte werden zum Minimum. */
export function snapCps(value: number, limits: Limits): number {
  if (!Number.isFinite(value)) return limits.cps_min;
  const snapped = Number((Math.round(value / limits.cps_step) * limits.cps_step).toFixed(decimalsOf(limits.cps_step)));
  return clamp(snapped, limits.cps_min, limits.cps_max);
}

export function stepCps(value: number, direction: 1 | -1, limits: Limits): number {
  return snapCps(snapCps(value, limits) + direction * limits.cps_step, limits);
}

/** Anzeigetext mit Dezimalkomma (De) oder Punkt (En). */
export function formatCps(value: number, limits: Limits, language: Language): string {
  const text = snapCps(value, limits).toFixed(decimalsOf(limits.cps_step));
  return language === "De" ? text.replace(".", ",") : text;
}

/** Grenzwert für Texte: "14" statt "14,0". */
export function formatLimit(value: number, language: Language): string {
  const text = String(Number(value.toFixed(1)));
  return language === "De" ? text.replace(".", ",") : text;
}

/** Position von `value` auf dem Slider in Prozent (0 bis 100). */
export function sliderPercent(value: number, limits: Limits): number {
  const span = limits.cps_max - limits.cps_min;
  if (span <= 0) return 0;
  return clamp(((value - limits.cps_min) / span) * 100, 0, 100);
}

/** Position der Regel-Markierung auf dem Slider in Prozent. */
export function markerPercent(limits: Limits): number {
  return sliderPercent(limits.rule_cps_limit, limits);
}

export function isOverRuleLimit(cps: number, limits: Limits): boolean {
  return cps > limits.rule_cps_limit;
}

export function ruleHintText(t: Texts, limits: Limits, language: Language): string {
  return format(t.ruleHint, { limit: formatLimit(limits.rule_cps_limit, language) });
}

// ---- Randomizer ----

export function strengthPercent(strength: number, limits: Limits): number {
  return clamp(Math.round(strength * 100), 0, Math.round(limits.randomizer_max * 100));
}

export function strengthFromPercent(percent: number, limits: Limits): number {
  const max = Math.round(limits.randomizer_max * 100);
  return Number((clamp(Math.round(percent), 0, max) / 100).toFixed(2));
}

// ---- Aktionsbereich unten ----

export type ActionView =
  | { kind: "toggle"; running: boolean; disabled: boolean }
  | { kind: "permission"; missing: PermissionKind[] }
  | { kind: "hook"; unsupported: boolean };

export function missingPermissions(state: AppState): PermissionKind[] {
  const missing: PermissionKind[] = [];
  if (!state.permissions.accessibility) missing.push("Accessibility");
  if (!state.permissions.input_monitoring) missing.push("InputMonitoring");
  return missing;
}

/** Ohne gewähltes Ziel startet die Engine bei aktivem Fokus-Check nicht. */
export function needsTarget(state: AppState): boolean {
  return state.config.focus_check_enabled && state.target_name === null;
}

export function actionView(state: AppState): ActionView {
  if (state.phase === "Blocked") {
    if (state.block === "Permission") return { kind: "permission", missing: missingPermissions(state) };
    return { kind: "hook", unsupported: state.platform !== "windows" };
  }
  if (state.phase === "Running") return { kind: "toggle", running: true, disabled: false };
  const busy = state.phase === "Capturing" || state.selecting_target;
  return { kind: "toggle", running: false, disabled: busy || needsTarget(state) };
}

// ---- Ziel und Hinweise ----

export interface TargetView {
  /** Text hinter "Ziel:". */
  name: string;
  hasTarget: boolean;
  /** Hinweis, warum ohne Ziel nicht gestartet werden kann. */
  warning: string | null;
}

export function targetView(state: AppState, t: Texts): TargetView {
  const hasTarget = state.target_name !== null;
  return {
    name: state.target_name ?? t.targetNone,
    hasTarget,
    warning: needsTarget(state) && !state.selecting_target ? t.targetRequired : null,
  };
}

export interface Hints {
  ruleHint: boolean;
  /** Hotkey-Zeile im Aufnahme-Modus. */
  capturing: boolean;
}

/** `cps` ist der angezeigte Wert, auch während des Ziehens, bevor Rust antwortet. */
export function hints(state: AppState, cps: number): Hints {
  return {
    ruleHint: isOverRuleLimit(cps, state.limits),
    capturing: state.phase === "Capturing",
  };
}

/** Der neuere von zwei Ständen. Antworten und Events kommen über getrennte Wege und können sich überholen. */
export function newerState(current: AppState | null, next: AppState): AppState {
  return current === null || next.revision >= current.revision ? next : current;
}
