import { describe, expect, it } from "vitest";
import { detectOs } from "./os";

const WIN_UA =
  "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36";
const MAC_UA =
  "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15";
const IPHONE_UA =
  "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1";
const IPAD_OLD_UA =
  "Mozilla/5.0 (iPad; CPU OS 13_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/13.0 Mobile/15E148 Safari/604.1";
const ANDROID_UA =
  "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Mobile Safari/537.36";
const LINUX_UA = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36";
const CROS_UA = "Mozilla/5.0 (X11; CrOS x86_64 14541.0.0) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36";

describe("detectOs", () => {
  it("erkennt Windows über userAgentData und über den User-Agent", () => {
    expect(detectOs({ platform: "Windows", userAgent: WIN_UA })).toBe("windows");
    expect(detectOs({ userAgent: WIN_UA })).toBe("windows");
    expect(detectOs({ platform: "", userAgent: WIN_UA })).toBe("windows");
  });

  it("erkennt macOS über userAgentData und über den User-Agent", () => {
    expect(detectOs({ platform: "macOS", userAgent: MAC_UA, maxTouchPoints: 0 })).toBe("macos");
    expect(detectOs({ userAgent: MAC_UA })).toBe("macos");
    expect(detectOs({ userAgent: MAC_UA, maxTouchPoints: 1 })).toBe("macos");
  });

  it("behandelt Windows-Geräte mit Touch weiter als Windows", () => {
    expect(detectOs({ userAgent: WIN_UA, maxTouchPoints: 10 })).toBe("windows");
  });

  it("erkennt iPadOS mit Mac-User-Agent über maxTouchPoints als unbekannt", () => {
    expect(detectOs({ userAgent: MAC_UA, maxTouchPoints: 5 })).toBe("unknown");
    expect(detectOs({ platform: "macOS", userAgent: MAC_UA, maxTouchPoints: 2 })).toBe("unknown");
  });

  it("stuft iPhone, iPad und Android als unbekannt ein", () => {
    expect(detectOs({ userAgent: IPHONE_UA, maxTouchPoints: 5 })).toBe("unknown");
    expect(detectOs({ userAgent: IPAD_OLD_UA, maxTouchPoints: 5 })).toBe("unknown");
    expect(detectOs({ platform: "Android", userAgent: ANDROID_UA, maxTouchPoints: 5 })).toBe("unknown");
    expect(detectOs({ userAgent: ANDROID_UA })).toBe("unknown");
  });

  it("stuft Linux und ChromeOS als unbekannt ein", () => {
    expect(detectOs({ userAgent: LINUX_UA })).toBe("unknown");
    expect(detectOs({ platform: "Linux", userAgent: LINUX_UA })).toBe("unknown");
    expect(detectOs({ platform: "Chrome OS", userAgent: CROS_UA })).toBe("unknown");
    expect(detectOs({ userAgent: CROS_UA })).toBe("unknown");
  });

  it("liefert unknown bei leeren oder unbekannten Angaben", () => {
    expect(detectOs({ userAgent: "" })).toBe("unknown");
    expect(detectOs({ platform: "Plan9", userAgent: WIN_UA })).toBe("unknown");
  });
});
