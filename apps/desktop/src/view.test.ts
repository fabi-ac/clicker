import { describe, expect, it } from "vitest";
import type { AppState } from "./bridge";
import { de } from "./i18n/de";
import { en } from "./i18n/en";
import { mockState } from "./mock";
import {
  newerState,
  actionView,
  formatCps,
  formatLimit,
  hints,
  isOverRuleLimit,
  markerPercent,
  missingPermissions,
  ruleHintText,
  sliderPercent,
  snapCps,
  statusView,
  stepCps,
  strengthFromPercent,
  strengthPercent,
  targetView,
} from "./view";

const limits = mockState("idle").limits;

function state(change: (s: AppState) => void): AppState {
  const s = mockState("idle");
  change(s);
  return s;
}

describe("snapCps", () => {
  it("rundet auf 0,1 und vermeidet Float-Reste", () => {
    expect(snapCps(14.04, limits)).toBe(14);
    expect(snapCps(14.06, limits)).toBe(14.1);
    expect(snapCps(0.1 + 0.2 + 10, limits)).toBe(10.3);
  });

  it("klemmt auf die Grenzen aus limits", () => {
    expect(snapCps(0, limits)).toBe(1);
    expect(snapCps(99, limits)).toBe(22);
    expect(snapCps(Number.NaN, limits)).toBe(1);
    expect(snapCps(5, { ...limits, cps_max: 8 })).toBe(5);
    expect(snapCps(9, { ...limits, cps_max: 8 })).toBe(8);
  });

  it("stepCps geht in 0,1-Schritten und bleibt in den Grenzen", () => {
    expect(stepCps(14, 1, limits)).toBe(14.1);
    expect(stepCps(14, -1, limits)).toBe(13.9);
    expect(stepCps(22, 1, limits)).toBe(22);
    expect(stepCps(1, -1, limits)).toBe(1);
  });
});

describe("formatCps und formatLimit", () => {
  it("nutzt Komma in Deutsch und Punkt in Englisch", () => {
    expect(formatCps(14, limits, "De")).toBe("14,0");
    expect(formatCps(14, limits, "En")).toBe("14.0");
    expect(formatCps(13.96, limits, "En")).toBe("14.0");
  });

  it("Grenzwert ohne überflüssige Nachkommastelle", () => {
    expect(formatLimit(14, "De")).toBe("14");
    expect(formatLimit(12.5, "De")).toBe("12,5");
    expect(formatLimit(12.5, "En")).toBe("12.5");
  });
});

describe("Slider und Markierung", () => {
  it("Markierung kommt aus rule_cps_limit", () => {
    expect(markerPercent(limits)).toBeCloseTo((13 / 21) * 100, 6);
    expect(markerPercent({ ...limits, rule_cps_limit: 11.5 })).toBeCloseTo(50, 6);
  });

  it("sliderPercent klemmt auf 0 bis 100", () => {
    expect(sliderPercent(1, limits)).toBe(0);
    expect(sliderPercent(22, limits)).toBe(100);
    expect(sliderPercent(50, limits)).toBe(100);
    expect(sliderPercent(-3, limits)).toBe(0);
  });

  it("Hinweis erst oberhalb der Regel-Grenze", () => {
    expect(isOverRuleLimit(14, limits)).toBe(false);
    expect(isOverRuleLimit(14.1, limits)).toBe(true);
    expect(hints(mockState("idle"), 14).ruleHint).toBe(false);
    expect(hints(mockState("idle"), 14.1).ruleHint).toBe(true);
  });

  it("Hinweistext enthält die Grenze aus limits", () => {
    expect(ruleHintText(de, limits, "De")).toBe("Autoclicker sind bis 14 CPS ausdrücklich erlaubt.");
    expect(ruleHintText(en, limits, "En")).toBe("Autoclickers are explicitly allowed up to 14 CPS.");
    expect(ruleHintText(en, { ...limits, rule_cps_limit: 12 }, "En")).toContain("12 CPS");
  });
});

describe("Randomizer-Stärke", () => {
  it("wandelt zwischen Anteil und Prozent und klemmt auf randomizer_max", () => {
    expect(strengthPercent(0.1, limits)).toBe(10);
    expect(strengthPercent(0.3, limits)).toBe(25);
    expect(strengthFromPercent(10, limits)).toBe(0.1);
    expect(strengthFromPercent(7, limits)).toBe(0.07);
    expect(strengthFromPercent(40, limits)).toBe(0.25);
    expect(strengthFromPercent(-5, limits)).toBe(0);
  });
});

describe("statusView", () => {
  it("bereit", () => {
    const v = statusView(mockState("idle"), de);
    expect(v).toMatchObject({ label: "Bereit", tone: "ready", detail: null });
  });

  it("aktiv", () => {
    expect(statusView(mockState("running"), de)).toMatchObject({ label: "Aktiv", tone: "active" });
  });

  it("gestoppt: Nutzer ohne Grund, Fokusverlust mit Grund", () => {
    const user = statusView(state((s) => (s.last_stop = "User")), de);
    expect(user).toMatchObject({ label: "Gestoppt", detail: null, tone: "stopped" });
    const focus = statusView(mockState("stopped-focus"), de);
    expect(focus).toMatchObject({ label: "Gestoppt", detail: "Fokus verloren", tone: "warning" });
    const hook = statusView(state((s) => (s.last_stop = "HookFailed")), en);
    expect(hook).toMatchObject({ label: "Stopped", detail: "input hook failed", tone: "error" });
  });

  it("Berechtigung fehlt und Hook-Ausfall", () => {
    expect(statusView(mockState("blocked-permission"), de)).toMatchObject({
      label: "Berechtigung fehlt",
      tone: "error",
    });
    expect(statusView(mockState("blocked-hook"), de).label).toBe("Eingabe blockiert");
    expect(statusView(mockState("blocked-hook", { platform: "other" }), de).label).toBe("Nicht unterstützt");
  });

  it("Aufnahme, Zielwahl, Einstellungsfehler", () => {
    expect(statusView(mockState("capturing"), de).tone).toBe("busy");
    expect(statusView(mockState("selecting"), de).label).toBe("Ziel wählen");
    expect(statusView(mockState("settings-error"), de).detail).toBe("Einstellungen zurückgesetzt");
  });

  it("der Schlüssel ändert sich nur mit dem Status", () => {
    const a = statusView(mockState("idle"), de).key;
    const b = statusView(mockState("idle"), en).key;
    expect(a).toBe(b);
    expect(a).not.toBe(statusView(mockState("running"), de).key);
  });
});

describe("actionView", () => {
  it("Start im Leerlauf, Stop beim Laufen", () => {
    expect(actionView(mockState("idle"))).toEqual({ kind: "toggle", running: false, disabled: false });
    expect(actionView(mockState("running"))).toEqual({ kind: "toggle", running: true, disabled: false });
  });

  it("Start gesperrt bei Aufnahme, Zielwahl und fehlendem Ziel", () => {
    expect(actionView(mockState("capturing"))).toMatchObject({ kind: "toggle", disabled: true });
    expect(actionView(mockState("selecting"))).toMatchObject({ kind: "toggle", disabled: true });
    const noTarget = state((s) => (s.config.focus_check_enabled = true));
    expect(actionView(noTarget)).toMatchObject({ kind: "toggle", disabled: true });
    const withTarget = state((s) => {
      s.config.focus_check_enabled = true;
      s.target_name = "Spiel";
    });
    expect(actionView(withTarget)).toMatchObject({ kind: "toggle", disabled: false });
  });

  it("Berechtigung: ein Button je fehlender Berechtigung", () => {
    const both = mockState("blocked-permission");
    expect(actionView(both)).toEqual({ kind: "permission", missing: ["Accessibility", "InputMonitoring"] });
    const one = state((s) => {
      s.phase = "Blocked";
      s.block = "Permission";
      s.permissions.input_monitoring = false;
    });
    expect(missingPermissions(one)).toEqual(["InputMonitoring"]);
  });

  it("Hook: unter Windows mit Wiederholen, sonst nicht unterstützt", () => {
    expect(actionView(mockState("blocked-hook"))).toEqual({ kind: "hook", unsupported: false });
    expect(actionView(mockState("blocked-hook", { platform: "macos" }))).toEqual({ kind: "hook", unsupported: true });
  });
});

describe("targetView", () => {
  it("zeigt Namen, sonst Platzhalter, und warnt nur ohne Ziel bei aktivem Check", () => {
    expect(targetView(mockState("idle"), de)).toEqual({ name: "kein Ziel gewählt", hasTarget: false, warning: null });
    const noTarget = state((s) => (s.config.focus_check_enabled = true));
    expect(targetView(noTarget, de).warning).toBe(de.targetRequired);
    expect(targetView(mockState("stopped-focus"), de).hasTarget).toBe(true);
    expect(targetView(mockState("selecting"), de).warning).toBeNull();
  });
});

describe("newerState", () => {
  const at = (revision: number) => state((s) => (s.revision = revision));

  it("übernimmt den ersten Stand", () => {
    expect(newerState(null, at(3)).revision).toBe(3);
  });

  it("verwirft eine ältere Antwort, die nach einem neueren Event eintrifft", () => {
    const current = at(5);
    expect(newerState(current, at(4))).toBe(current);
  });

  it("übernimmt gleiche und neuere Stände", () => {
    expect(newerState(at(5), at(5)).revision).toBe(5);
    expect(newerState(at(5), at(6)).revision).toBe(6);
  });
});
