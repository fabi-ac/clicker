import type { Os } from "./os";
import type { LoadResult } from "./release";
import { ASSET_MACOS, ASSET_WINDOWS } from "./release";

/** Zustand der Downloads, inklusive Laden. */
export type DownloadState = LoadResult | { kind: "loading" };

const MOCK_STATES = ["ok", "no-asset", "rate-limit", "no-release", "error", "loading"] as const;
const MOCK_OS = ["windows", "macos", "unknown"] as const;

function pick<T extends string>(allowed: readonly T[], value: string | null): T | null {
  return allowed.find((candidate) => candidate === value) ?? null;
}

/** Vorschau-Zustand aus `?mock=`. Ohne exakt gültigen Wert immer `null`, also echter Abruf. */
export function mockState(value: string | null, repo: string): DownloadState | null {
  const name = pick(MOCK_STATES, value);
  const base = `https://github.com/${repo}/releases`;
  switch (name) {
    case null:
      return null;
    case "ok":
      return {
        kind: "ok",
        release: {
          tag: "v1.0.0",
          pageUrl: `${base}/tag/v1.0.0`,
          windowsUrl: `${base}/download/v1.0.0/${ASSET_WINDOWS}`,
          macosUrl: `${base}/download/v1.0.0/${ASSET_MACOS}`,
        },
      };
    case "no-asset":
      return {
        kind: "no-asset",
        release: { tag: "v1.0.0", pageUrl: `${base}/tag/v1.0.0`, windowsUrl: null, macosUrl: null },
      };
    case "rate-limit":
    case "no-release":
    case "error":
    case "loading":
      return { kind: name };
  }
}

/** Betriebssystem-Vorschau aus `?os=`. Ohne exakt gültigen Wert `null`, also echte Erkennung. */
export function mockOs(value: string | null): Os | null {
  return pick(MOCK_OS, value);
}
