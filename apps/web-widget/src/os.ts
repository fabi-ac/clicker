export type Os = "windows" | "macos" | "unknown";

export interface OsInput {
  /** `navigator.userAgentData?.platform`, falls vorhanden. */
  platform?: string | undefined;
  userAgent: string;
  maxTouchPoints?: number | undefined;
}

const MOBILE = /android|iphone|ipad|ipod|mobile|crios|fxios/i;

/**
 * Erkennung nach bestem Wissen. Alles, was nicht eindeutig Windows oder macOS am Desktop ist
 * (Mobilgeräte, iPadOS mit Mac-User-Agent, Linux, ChromeOS), ist "unknown".
 */
export function detectOs({ platform, userAgent, maxTouchPoints }: OsInput): Os {
  if (MOBILE.test(userAgent)) {
    return "unknown";
  }
  const hinted = platform?.trim().toLowerCase() ?? "";
  let os: Os;
  if (hinted !== "") {
    os = hinted === "windows" ? "windows" : hinted === "macos" ? "macos" : "unknown";
  } else if (/windows nt/i.test(userAgent)) {
    os = "windows";
  } else if (/macintosh|mac os x/i.test(userAgent)) {
    os = "macos";
  } else {
    os = "unknown";
  }
  // iPadOS meldet sich als Mac, hat aber einen Touchscreen. Kein Mac hat mehr als einen Touchpunkt.
  if (os === "macos" && (maxTouchPoints ?? 0) > 1) {
    return "unknown";
  }
  return os;
}
