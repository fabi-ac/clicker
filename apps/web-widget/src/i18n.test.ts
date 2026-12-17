import { describe, expect, it } from "vitest";
import { de, en, format, pickLang, texts } from "./i18n";

const EM_DASH = "\u2014";

describe("i18n", () => {
  it("hat in beiden Sprachen dieselben Schlüssel", () => {
    expect(Object.keys(en).sort()).toEqual(Object.keys(de).sort());
  });

  it("hat keine leeren Texte", () => {
    for (const table of [de, en]) {
      for (const [key, value] of Object.entries(table)) {
        expect(value.trim().length, key).toBeGreaterThan(0);
      }
    }
  });

  it("enthält keinen Gedankenstrich", () => {
    for (const table of [de, en]) {
      for (const [key, value] of Object.entries(table)) {
        expect(value.includes(EM_DASH), key).toBe(false);
      }
    }
  });

  it("nutzt in beiden Sprachen dieselben Platzhalter", () => {
    const names = (s: string) => [...s.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort();
    for (const key of Object.keys(de) as (keyof typeof de)[]) {
      expect(names(en[key]), key).toEqual(names(de[key]));
    }
  });

  it("schreibt deutsche Texte mit ß und Umlauten", () => {
    const all = Object.values(de).join(" ");
    expect(all).toMatch(/[äöüß]/);
    expect(all.includes("ae ")).toBe(false);
  });

  it("wählt die Sprache: Parameter vor Browsersprache", () => {
    expect(pickLang("de", "en-US")).toBe("de");
    expect(pickLang("en", "de-DE")).toBe("en");
    expect(pickLang("DE", "en-US")).toBe("en");
    expect(pickLang(null, "de-AT")).toBe("de");
    expect(pickLang(null, "DE")).toBe("de");
    expect(pickLang(null, "en-GB")).toBe("en");
    expect(pickLang("fr", "de-DE")).toBe("de");
    expect(pickLang(null, "")).toBe("en");
  });

  it("liefert die Tabelle zur Sprache", () => {
    expect(texts("de")).toBe(de);
    expect(texts("en")).toBe(en);
  });

  it("ersetzt Platzhalter und lässt unbekannte stehen", () => {
    expect(format("Noch {s} s", { s: "3" })).toBe("Noch 3 s");
    expect(format("{a} {b}", { a: "x" })).toBe("x {b}");
  });
});
