/**
 * CPS-Berechnung aus Zeitstempeln in ms (`performance.now()`), ohne DOM.
 *
 * Der Test beginnt mit dem ersten Klick (`stamps[0]`) und dauert TEST_MS. Das Intervall ist
 * halboffen: [Start, Start + TEST_MS). Ein Klick genau bei Start + TEST_MS zählt nicht mehr,
 * passend dazu ist der Test dann schon beendet (`isFinished`).
 */
export const TEST_MS = 5000;
export const LIVE_WINDOW_MS = 1000;

/** Zählt der Klick zum Zeitpunkt `at` noch für den Test, dessen Zählung `stamps` bisher enthält? */
export function acceptsClick(stamps: readonly number[], at: number): boolean {
  const start = stamps[0];
  return start === undefined || at - start < TEST_MS;
}

function counted(stamps: readonly number[]): readonly number[] {
  const start = stamps[0];
  return start === undefined ? stamps : stamps.filter((stamp) => stamp - start < TEST_MS);
}

/**
 * Live-CPS: Anzahl der Klicks in den letzten 1000 ms, also im Fenster (jetzt - 1000, jetzt].
 * Bewusst keine Hochrechnung: in der ersten Sekunde zeigt der Wert die bisherigen Klicks und
 * liegt damit eher zu niedrig als zu hoch. Eine Hochrechnung aus einem oder zwei Klicks würde
 * stark ausschlagen. Nach Testende wird `now` auf das Testende gedeckelt, der Wert bleibt stehen.
 */
export function liveCps(stamps: readonly number[], now: number): number {
  const start = stamps[0];
  if (start === undefined) {
    return 0;
  }
  const end = Math.min(now, start + TEST_MS);
  return counted(stamps).filter((stamp) => stamp > end - LIVE_WINDOW_MS && stamp <= end).length;
}

/** Endergebnis: gezählte Klicks geteilt durch die Testdauer in Sekunden. */
export function finalCps(stamps: readonly number[]): number {
  return counted(stamps).length / (TEST_MS / 1000);
}

export function remainingMs(stamps: readonly number[], now: number): number {
  const start = stamps[0];
  return start === undefined ? TEST_MS : Math.max(0, start + TEST_MS - now);
}

export function isFinished(stamps: readonly number[], now: number): boolean {
  const start = stamps[0];
  return start !== undefined && now - start >= TEST_MS;
}
