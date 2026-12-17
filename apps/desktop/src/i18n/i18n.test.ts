import { describe, expect, it } from "vitest";
import { ERROR_CODES, STOP_REASONS } from "../bridge";
import { de } from "./de";
import { en } from "./en";
import { errorText, format, stopDetail, texts } from "./index";

describe("Sprachdateien", () => {
  it("haben dieselben Schlüssel", () => {
    expect(Object.keys(en).sort()).toEqual(Object.keys(de).sort());
  });

  it("enthalten keinen leeren Text", () => {
    for (const [name, table] of [
      ["de", de],
      ["en", en],
    ] as const) {
      for (const [key, value] of Object.entries(table)) {
        expect(value.trim(), `${name}.${key}`).not.toBe("");
      }
    }
  });

  it("enthalten keinen Gedankenstrich und keine Ersatzumlaute", () => {
    for (const value of [...Object.values(de), ...Object.values(en)]) {
      expect(value).not.toContain("\u2014");
    }
    for (const value of Object.values(de)) {
      expect(value).not.toMatch(/fuer|ueber|koenn|waehl|zurueck|pruef|loesch|unterstuetz/i);
    }
  });

  it("haben dieselben Platzhalter", () => {
    for (const key of Object.keys(de) as (keyof typeof de)[]) {
      const names = (text: string) => [...text.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort();
      expect(names(en[key]), key).toEqual(names(de[key]));
    }
  });
});

describe("Pflichttexte", () => {
  it("Slider-Marke", () => {
    expect(de.safeMarker).toBe("safe to use auf fabi.ac");
    expect(en.safeMarker).toBe("safe to use on fabi.ac");
  });

  it("Regelhinweis", () => {
    expect(format(de.ruleHint, { limit: "14" })).toBe("Autoclicker sind bis 14 CPS ausdrücklich erlaubt.");
    expect(format(en.ruleHint, { limit: "14" })).toBe("Autoclickers are explicitly allowed up to 14 CPS.");
  });

  it("nicht unterstütztes System", () => {
    expect(de.blockUnsupported).toBe("Dieses System wird noch nicht unterstützt.");
  });
});

describe("Zuordnung", () => {
  it("jeder Fehlercode hat in beiden Sprachen einen Text", () => {
    for (const language of ["De", "En"] as const) {
      for (const code of ERROR_CODES) {
        expect(errorText(texts(language), code).length).toBeGreaterThan(0);
      }
    }
  });

  it("jeder Stoppgrund außer User hat einen Zusatz", () => {
    const t = texts("De");
    expect(stopDetail(t, "User")).toBeNull();
    for (const reason of STOP_REASONS.filter((r) => r !== "User")) {
      expect(stopDetail(t, reason)).toBeTruthy();
    }
  });

  it("format lässt unbekannte Platzhalter stehen", () => {
    expect(format("a {x} {y}", { x: "1" })).toBe("a 1 {y}");
  });
});
