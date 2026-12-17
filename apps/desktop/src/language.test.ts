import { describe, expect, it } from "vitest";
import { pickLanguage } from "./language";

describe("pickLanguage", () => {
  it("follows an explicit setting", () => {
    expect(pickLanguage("De", "en-US")).toBe("De");
    expect(pickLanguage("En", "de-DE")).toBe("En");
  });

  it("uses German for German system locales", () => {
    for (const locale of ["de", "de-DE", "de-AT", "DE-ch"]) {
      expect(pickLanguage("System", locale)).toBe("De");
    }
  });

  it("uses English for everything else", () => {
    for (const locale of ["en-US", "fr-FR", "", "den", "nl-DE"]) {
      expect(pickLanguage("System", locale)).toBe("En");
    }
  });
});
