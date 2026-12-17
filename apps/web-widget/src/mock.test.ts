import { describe, expect, it } from "vitest";
import { mockOs, mockState } from "./mock";

describe("mock", () => {
  it("greift nie ohne gültigen Parameter", () => {
    for (const value of [null, "", "OK", "okk", "true", "1", "__proto__", "constructor", "toString"]) {
      expect(mockState(value, "fabi-ac/clicker")).toBeNull();
    }
    expect(mockOs(null)).toBeNull();
    expect(mockOs("linux")).toBeNull();
    expect(mockOs("toString")).toBeNull();
  });

  it("liefert alle Zustände", () => {
    expect(mockState("ok", "a/b")).toMatchObject({ kind: "ok" });
    expect(mockState("no-asset", "a/b")).toMatchObject({ kind: "no-asset" });
    expect(mockState("rate-limit", "a/b")).toEqual({ kind: "rate-limit" });
    expect(mockState("no-release", "a/b")).toEqual({ kind: "no-release" });
    expect(mockState("error", "a/b")).toEqual({ kind: "error" });
    expect(mockState("loading", "a/b")).toEqual({ kind: "loading" });
  });

  it("erkennt die Betriebssysteme", () => {
    expect(mockOs("windows")).toBe("windows");
    expect(mockOs("macos")).toBe("macos");
    expect(mockOs("unknown")).toBe("unknown");
  });
});
