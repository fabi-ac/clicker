import { describe, expect, it } from "vitest";
import { acceptsClick, finalCps, isFinished, liveCps, remainingMs, TEST_MS } from "./cps";

describe("cps", () => {
  it("hat 5 Sekunden Testdauer", () => {
    expect(TEST_MS).toBe(5000);
  });

  it("liefert ohne Klicks Nullwerte und volle Restzeit", () => {
    expect(finalCps([])).toBe(0);
    expect(liveCps([], 123)).toBe(0);
    expect(remainingMs([], 123)).toBe(TEST_MS);
    expect(isFinished([], 1e9)).toBe(false);
  });

  it("zählt einen Klick als 0,2 CPS im Endergebnis", () => {
    expect(finalCps([1000])).toBeCloseTo(0.2);
    expect(isFinished([1000], 5999)).toBe(false);
    expect(isFinished([1000], 6000)).toBe(true);
  });

  it("startet die Zeit mit dem ersten Klick", () => {
    expect(remainingMs([1000], 1000)).toBe(5000);
    expect(remainingMs([1000], 3500)).toBe(2500);
    expect(remainingMs([1000], 6000)).toBe(0);
    expect(remainingMs([1000], 9000)).toBe(0);
  });

  it("zählt einen Klick genau bei 5000 ms nach dem Start nicht mehr mit", () => {
    const start = 100;
    expect(acceptsClick([], start)).toBe(true);
    expect(acceptsClick([start], start + 4999.9)).toBe(true);
    expect(acceptsClick([start], start + 5000)).toBe(false);
    expect(acceptsClick([start], start + 7000)).toBe(false);
    expect(finalCps([start, start + 4999, start + 5000, start + 6000])).toBeCloseTo(2 / 5);
  });

  it("berechnet 50 Klicks in 5 Sekunden als 10 CPS", () => {
    const stamps = Array.from({ length: 50 }, (_, i) => 200 + i * 100);
    expect(finalCps(stamps)).toBe(10);
  });

  it("zählt live die Klicks der letzten Sekunde", () => {
    const stamps = [0, 100, 200, 1100, 1500, 2000];
    expect(liveCps(stamps, 2000)).toBe(3);
    // Ein Klick, der genau 1000 ms alt ist, zählt nicht mehr.
    expect(liveCps(stamps, 1000)).toBe(2);
    expect(liveCps(stamps, 1100)).toBe(2);
    expect(liveCps(stamps, 1099.9)).toBe(2);
    expect(liveCps([500], 500)).toBe(1);
  });

  it("friert die Live-Anzeige am Testende ein und ignoriert späte Klicks", () => {
    const stamps = [0, 1000, 2000, 3000, 4000, 4900, 5000, 5500];
    expect(liveCps(stamps, 4950)).toBe(2);
    // Ab dem Ende gilt das Fenster (4000, 5000]: nur der Klick bei 4900 zählt, 4000 ist 1000 ms alt.
    expect(liveCps(stamps, 5000)).toBe(1);
    expect(liveCps(stamps, 60_000)).toBe(1);
  });
});
