import { describe, expect, it } from "vitest";
import sample from "./bridge.sample.json";
import { isAppState, isCaptureResult, isIpcError, toIpcError, IpcFailure } from "./bridge";
import { MOCK_NAMES, mockState } from "./mock";

/** Tiefe Kopie, damit ein Test das Beispiel verändern kann. */
function copy<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T;
}

function omit(value: object, key: string): Record<string, unknown> {
  return Object.fromEntries(Object.entries(value).filter(([name]) => name !== key));
}

describe("bridge.sample.json", () => {
  it("der Zustand erfüllt isAppState", () => {
    expect(isAppState(sample.state)).toBe(true);
  });

  it("alle Aufnahme-Ergebnisse erfüllen isCaptureResult", () => {
    expect(sample.captures.length).toBeGreaterThan(0);
    for (const capture of sample.captures) {
      expect(isCaptureResult(capture)).toBe(true);
    }
  });

  it("der Fehler erfüllt isIpcError", () => {
    expect(isIpcError(sample.error)).toBe(true);
  });
});

describe("exakte Schlüsselmenge", () => {
  const nested = ["config", "limits", "permissions"] as const;

  it("ein zusätzlicher Schlüssel auf oberster Ebene ist rot", () => {
    const state: Record<string, unknown> = copy(sample.state);
    state["extra"] = 1;
    expect(isAppState(state)).toBe(false);
  });

  it("ein fehlender Schlüssel auf oberster Ebene ist rot", () => {
    for (const key of Object.keys(sample.state)) {
      expect(isAppState(omit(sample.state, key)), `ohne ${key}`).toBe(false);
    }
  });

  it("zusätzliche und fehlende Schlüssel in config, limits, permissions sind rot", () => {
    for (const name of nested) {
      const withExtra = copy(sample.state);
      Object.assign(withExtra[name], { extra: 1 });
      expect(isAppState(withExtra), `extra in ${name}`).toBe(false);

      for (const key of Object.keys(sample.state[name])) {
        const without = { ...copy(sample.state), [name]: omit(sample.state[name], key) };
        expect(isAppState(without), `${name} ohne ${key}`).toBe(false);
      }
    }
  });

  it("Hotkey: zusätzlicher oder fehlender Schlüssel ist rot", () => {
    const extra = copy(sample.state);
    Object.assign(extra.config.hotkey, { extra: 1 });
    expect(isAppState(extra)).toBe(false);
    const state = copy(sample.state);
    const missing = { ...state, config: { ...state.config, hotkey: omit(state.config.hotkey, "label") } };
    expect(isAppState(missing)).toBe(false);
  });

  it("ein Hotkey ohne Belegung (null) ist gültig", () => {
    const state = copy(sample.state);
    expect(isAppState({ ...state, config: { ...state.config, hotkey: null } })).toBe(true);
  });

  it("unbekannte Enum-Werte sind rot", () => {
    expect(isAppState({ ...copy(sample.state), phase: "Paused" })).toBe(false);
    expect(isAppState({ ...copy(sample.state), platform: "linux" })).toBe(false);
    expect(isAppState({ ...copy(sample.state), last_stop: "Crash" })).toBe(false);
    expect(isAppState({ ...copy(sample.state), block: "Other" })).toBe(false);
  });

  it("Capture: zusätzliche Schlüssel und unbekannte Werte sind rot", () => {
    expect(isCaptureResult("Captured")).toBe(false);
    expect(isCaptureResult({ Rejected: "Nope" })).toBe(false);
    expect(isCaptureResult({ Rejected: "NoTarget", extra: 1 })).toBe(false);
    expect(isCaptureResult({ Captured: { label: "F", trigger: { Key: 70 }, extra: 1 } })).toBe(false);
    expect(isCaptureResult({ Captured: { label: "F", trigger: { Mouse: "X3" } } })).toBe(false);
  });

  it("IpcError: Schlüsselmenge und Code werden geprüft", () => {
    expect(isIpcError({ code: "NoTarget" })).toBe(false);
    expect(isIpcError({ code: "NoTarget", context: null, extra: 1 })).toBe(false);
    expect(isIpcError({ code: "Other", context: null })).toBe(false);
    expect(isIpcError({ code: "PlatformError", context: "Text" })).toBe(true);
  });
});

describe("toIpcError", () => {
  it("übernimmt gültige Fehler und macht aus allem anderen PlatformError", () => {
    expect(toIpcError({ code: "NoTarget", context: null })).toEqual({ code: "NoTarget", context: null });
    expect(toIpcError(new IpcFailure({ code: "InvalidValue", context: null }))).toEqual({
      code: "InvalidValue",
      context: null,
    });
    expect(toIpcError("kaputt").code).toBe("PlatformError");
    expect(toIpcError(new Error("x"))).toEqual({ code: "PlatformError", context: "x" });
  });
});

describe("Mock-Zustände", () => {
  it("erfüllen alle isAppState", () => {
    for (const name of MOCK_NAMES) {
      expect(isAppState(mockState(name)), name).toBe(true);
    }
  });

  it("over_rule_limit folgt dem CPS-Wert", () => {
    expect(mockState("idle").over_rule_limit).toBe(false);
    expect(mockState("over-limit").over_rule_limit).toBe(true);
    expect(mockState("idle", { cps: 14.1 }).over_rule_limit).toBe(true);
  });
});
