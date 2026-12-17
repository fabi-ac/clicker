import { describe, expect, it } from "vitest";
import { configuredRepo, DEFAULT_REPO, parseRepo } from "./repo";

describe("parseRepo", () => {
  it("uses the default without a value", () => {
    expect(parseRepo(null)).toBe(DEFAULT_REPO);
    expect(parseRepo("")).toBe(DEFAULT_REPO);
  });

  it("accepts owner/name", () => {
    expect(parseRepo("fabi-ac/clicker")).toBe("fabi-ac/clicker");
    expect(parseRepo("some.org/my_repo-2")).toBe("some.org/my_repo-2");
  });

  it("falls back to the default for anything else", () => {
    for (const bad of ["clicker", "a/b/c", "a/", "/b", "a b/c", "a/b?x=1", "../x", "a/b#c", "https://evil.example/a/b"]) {
      expect(parseRepo(bad)).toBe(DEFAULT_REPO);
    }
  });
});

describe("configuredRepo", () => {
  it("nimmt das Repo aus der Build-Konfiguration und nie aus der Adresse", () => {
    expect(configuredRepo(undefined)).toBe(DEFAULT_REPO);
    expect(configuredRepo("some-org/fork")).toBe("some-org/fork");
    expect(configuredRepo("kein repo")).toBe(DEFAULT_REPO);
  });
});
