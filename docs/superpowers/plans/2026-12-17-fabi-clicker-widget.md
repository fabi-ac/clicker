# fabi.ac Clicker, Teil 4: Web-Widget (Etappe 5) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Das Widget ist eine statische Seite für die Einbettung per iframe: Es zeigt die aktuelle Version mit beiden Downloads, hebt den zum Betriebssystem passenden hervor und bietet einen CPS-Test über 5 Sekunden.

**Architecture:** Alle Logik steckt in reinen Funktionen ohne DOM (`os.ts`, `release.ts`, `cps.ts`, `i18n.ts`, `mock.ts`) und ist mit Vitest in Node getestet. Abruf, Speicher und Uhr werden `loadRelease` als Abhängigkeiten übergeben. Der DOM-Code (`view-downloads.ts`, `view-tester.ts`, `main.ts`) ist dünn, baut nur mit `createElement` und `textContent` und hat keine eigenen Tests.

**Tech Stack:** Vite 8, TypeScript 6.0 strict, Vitest 5, reines CSS. Kein Framework, keine neuen Abhängigkeiten.

**Spec:** `docs/superpowers/specs/2026-12-16-fabi-clicker-design.md` (dazu `CLAUDE.md`), hier Abschnitte 12, 11.1 und 14.

Dieser Plan deckt Etappe 5 aus Abschnitt 16 der Spec ab. Der gesamte Code wurde vorab in einem Wegwerf-Worktree gebaut (von einem Sonnet-Subagent, danach gegengelesen): `pnpm check:ts` grün mit 50 Tests im Widget-Paket, Build mit der CSP ohne Verstöße, Screenshots der Zustände in 280, 360 und 720 px angesehen (Stichprobe), CPS-Test im Headless-Chrome mit echten Mausklicks durchlaufen. Nicht geprüft: Safari, Firefox, Touch, Screenreader, der Erfolgsfall gegen ein echtes Release und GitHub Pages.

## Global Constraints

- Arbeitsverzeichnis ist das Repo-Wurzelverzeichnis. Arbeit auf dem Branch `feat/widget`, abgezweigt von `main`.
- Kein Push, kein Anlegen eines GitHub-Repos, kein Tag, kein Aktivieren von GitHub Pages. Dafür braucht es jeweils eine eigene Freigabe des Maintainers.
- Keine neuen Abhängigkeiten, auch keine devDependencies.
- Kein `any`. Kein `innerHTML`, nur `createElement` und `textContent`.
- Feste Asset-Namen: `fabi-clicker-windows-x64.exe` und `fabi-clicker-macos-universal.dmg`. Default-Repo `fabi-ac/clicker`.
- Das Widget lädt außer `https://api.github.com` nichts nach, setzt keine Cookies und sendet kein Token. Links aus der API-Antwort werden nur übernommen, wenn sie auf `https://github.com/` zeigen.
- CSP in `index.html`: `default-src 'self'; connect-src https://api.github.com; img-src 'self' data:; style-src 'self'; font-src 'self'; base-uri 'none'`. Keine Inline-Skripte und keine Inline-Styles.
- Der CPS-Test zählt nur `pointerdown` mit `isTrusted`, `button === 0` und `isPrimary`. Tastatur zählt nicht. Dauer 5 Sekunden ab dem ersten Klick.
- Keine Aussagen zu Anti-Cheat. Texte ohne Em-Dash (U+2014).
- Beim Ausprobieren im Browser nicht ohne `?mock=` laden, solange das Repo nicht existiert: Die Seite fragt sonst die GitHub-API nach dem Default-Repo.
- Keine absoluten lokalen Pfade und keine Secrets in committeten Dateien.
- Commits enden mit der Zeile `Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>`.

Festlegungen, die über die Spec hinausgehen:

- Live-CPS ist die Zahl der Klicks in den letzten 1000 ms, ohne Hochrechnung. In der ersten Sekunde liegt der Wert dadurch eher zu niedrig.
- Das Testintervall ist halboffen: Ein Klick genau 5000 ms nach dem ersten zählt nicht mehr.
- Fehlt im Release nur eine der beiden Dateien, bleibt deren Button sichtbar, führt zur Release-Seite und trägt den Hinweis „Diese Datei fehlt im Release.“ Fehlen beide, gilt der Zustand „kein passendes Asset“.
- Status 404 der API heißt „noch kein Release“ und wird als eigener Zustand gezeigt.
- Zwischengespeichert wird nur ein Erfolg, im Format der GitHub-Antwort, damit beim Lesen derselbe Parser prüft.
- Vorschau ohne Netz über `?mock=ok|no-asset|rate-limit|no-release|error|loading` und `&os=windows|macos|unknown`. Ohne exakt gültigen Wert greift der Mock nie.
- Die Wortmarke zeigt das Pixel-Maus-Logo wie die Desktop-App.

## Review Focus

1. Die API liefert eine Download-Adresse, die nicht auf github.com zeigt (manipulierte Antwort, falsches Repo per `?repo=`). Erwartet: Der Link wird verworfen. Test in Task 2.
2. `sessionStorage` ist im iframe gesperrt und wirft schon beim Zugriff. Erwartet: Das Widget arbeitet ohne Cache weiter. Test in Task 2 (werfender Speicher), Zugriff in `main.ts` abgesichert.
3. Das Kontingent der API ist aufgebraucht (403 mit `x-ratelimit-remaining: 0` oder 429). Erwartet: eigener Hinweis und Link zur Release-Seite, kein endloses Laden. Test in Task 2.
4. Ein iPad meldet sich als Mac. Erwartet: kein Download hervorgehoben, Hinweis auf Desktop-Programm. Test in Task 1.
5. Jemand hält Enter gedrückt oder ein Skript feuert synthetische Klicks auf die Klickfläche. Erwartet: zählt nicht. Kein automatischer Test (braucht einen Browser), Handprobe in Task 5.

---

### Task 1: Betriebssystem-Erkennung und Texte

**Files:**
- Create: `apps/web-widget/src/os.ts`, `os.test.ts`, `i18n.ts`, `i18n.test.ts`

**Interfaces:**
- Produces: `detectOs(input: { platform?: string; userAgent: string; maxTouchPoints?: number }): Os` mit `Os = "windows" | "macos" | "unknown"`. `Lang = "de" | "en"`, `pickLang(param: string | null, navigatorLang: string): Lang`, `texts(lang): Texts`, `format(template, values)`.

- [ ] **Step 1: Branch anlegen, fehlschlagende Tests schreiben**

```bash
git switch -c feat/widget
```

`apps/web-widget/src/os.test.ts`:

```ts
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
```

`apps/web-widget/src/i18n.test.ts`:

```ts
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
```

- [ ] **Step 2: Fehlschlag prüfen**

Run: `pnpm --filter @fabi-clicker/web-widget test`
Expected: FAIL, `./os` und `./i18n` lassen sich nicht auflösen.

- [ ] **Step 3: Umsetzen**

`apps/web-widget/src/os.ts`:

```ts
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
```

`apps/web-widget/src/i18n.ts`:

```ts
export type Lang = "de" | "en";

export interface Texts {
  htmlTitle: string;
  downloadsTitle: string;
  loading: string;
  version: string;
  downloadWindows: string;
  downloadMacos: string;
  matchesSystem: string;
  desktopOnly: string;
  fileMissing: string;
  noAsset: string;
  rateLimit: string;
  noRelease: string;
  error: string;
  releasePage: string;
  externalLink: string;
  testerTitle: string;
  padIdle: string;
  padRunning: string;
  padDone: string;
  padLabel: string;
  cpsLabel: string;
  timeLeft: string;
  resultText: string;
  testHint: string;
  reset: string;
}

export const de: Texts = {
  htmlTitle: "fabi.ac Clicker: Download und CPS-Test",
  downloadsTitle: "Download",
  loading: "Lade die aktuelle Version …",
  version: "Aktuelle Version: {tag}",
  downloadWindows: "Windows (.exe)",
  downloadMacos: "macOS (.dmg)",
  matchesSystem: "Passt zu deinem System",
  desktopOnly: "Der Clicker ist ein Desktop-Programm für Windows und macOS.",
  fileMissing: "Diese Datei fehlt im Release.",
  noAsset: "Das aktuelle Release enthält noch keine Downloads.",
  rateLimit: "GitHub hat Anfragen aus diesem Netzwerk vorübergehend begrenzt. Bitte versuche es später noch einmal.",
  noRelease: "Es gibt noch kein Release.",
  error: "Die aktuelle Version konnte nicht geladen werden.",
  releasePage: "Zur Release-Seite",
  externalLink: "öffnet in einem neuen Tab",
  testerTitle: "CPS-Test",
  padIdle: "Hier klicken, um zu starten",
  padRunning: "Weiterklicken",
  padDone: "Test beendet",
  padLabel: "Klickfläche für den CPS-Test, nur Mausklicks zählen",
  cpsLabel: "Klicks pro Sekunde",
  timeLeft: "Noch {s} s",
  resultText: "Ergebnis: {cps} CPS ({n} Klicks in 5 Sekunden)",
  testHint: "Der Test startet mit dem ersten Klick und dauert 5 Sekunden. Nur Klicks mit der linken Maustaste zählen, die Tastatur nicht.",
  reset: "Zurücksetzen",
};

export const en: Texts = {
  htmlTitle: "fabi.ac Clicker: download and CPS test",
  downloadsTitle: "Download",
  loading: "Loading the latest version …",
  version: "Latest version: {tag}",
  downloadWindows: "Windows (.exe)",
  downloadMacos: "macOS (.dmg)",
  matchesSystem: "Matches your system",
  desktopOnly: "The clicker is a desktop program for Windows and macOS.",
  fileMissing: "This file is missing from the release.",
  noAsset: "The latest release does not contain any downloads yet.",
  rateLimit: "GitHub has temporarily limited requests from this network. Please try again later.",
  noRelease: "There is no release yet.",
  error: "The latest version could not be loaded.",
  releasePage: "Go to the release page",
  externalLink: "opens in a new tab",
  testerTitle: "CPS test",
  padIdle: "Click here to start",
  padRunning: "Keep clicking",
  padDone: "Test finished",
  padLabel: "Click area for the CPS test, only mouse clicks count",
  cpsLabel: "Clicks per second",
  timeLeft: "{s} s left",
  resultText: "Result: {cps} CPS ({n} clicks in 5 seconds)",
  testHint: "The test starts with the first click and lasts 5 seconds. Only left mouse button clicks count, the keyboard does not.",
  reset: "Reset",
};

export function pickLang(param: string | null, navigatorLang: string): Lang {
  if (param === "de" || param === "en") {
    return param;
  }
  return navigatorLang.toLowerCase().startsWith("de") ? "de" : "en";
}

export function texts(lang: Lang): Texts {
  return lang === "de" ? de : en;
}

/** Ersetzt `{name}` durch den Wert. Unbekannte Platzhalter bleiben stehen. */
export function format(template: string, values: Readonly<Record<string, string>>): string {
  return template.replace(/\{(\w+)\}/g, (match, name: string) => values[name] ?? match);
}
```

- [ ] **Step 4: Tests, Typecheck, Lint, Commit**

Run: `pnpm --filter @fabi-clicker/web-widget test && pnpm --filter @fabi-clicker/web-widget typecheck && pnpm lint`
Expected: alle Tests grün, keine Fehler.

```bash
git add apps/web-widget/src/os.ts apps/web-widget/src/os.test.ts apps/web-widget/src/i18n.ts apps/web-widget/src/i18n.test.ts
git commit -m "feat(widget): Betriebssystem-Erkennung und Texte in Deutsch und Englisch" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"
```

---

### Task 2: Release-Abruf mit Fehlerzuständen und Cache

**Files:**
- Create: `apps/web-widget/src/release.ts`, `release.test.ts`

**Interfaces:**
- Produces: `ASSET_WINDOWS`, `ASSET_MACOS`, `CACHE_TTL_MS`, `releasePageUrl(repo)`, `parseRelease(json: unknown): Release | null`, `classifyResponse(status, remainingHeader): "ok" | "rate-limit" | "not-found" | "error"`, `cacheKey(repo)`, `loadRelease(repo, deps: { fetch, storage, now }): Promise<LoadResult>`. `LoadResult` hat die Varianten `ok` und `no-asset` (je mit `release`), `rate-limit`, `no-release`, `error`. `Release = { tag, pageUrl, windowsUrl, macosUrl }`.

- [ ] **Step 1: Fehlschlagenden Test schreiben**

`apps/web-widget/src/release.test.ts`:

```ts
import { describe, expect, it } from "vitest";
import {
  ASSET_MACOS,
  ASSET_WINDOWS,
  CACHE_TTL_MS,
  cacheKey,
  classifyResponse,
  loadRelease,
  parseRelease,
  releasePageUrl,
  type FetchLike,
  type StorageLike,
} from "./release";

const REPO = "fabi-ac/clicker";
const BASE = "https://github.com/fabi-ac/clicker/releases/download/v1.2.3";
const WIN_URL = `${BASE}/${ASSET_WINDOWS}`;
const MAC_URL = `${BASE}/${ASSET_MACOS}`;

function rawRelease(overrides: Record<string, unknown> = {}): Record<string, unknown> {
  return {
    tag_name: "v1.2.3",
    html_url: "https://github.com/fabi-ac/clicker/releases/tag/v1.2.3",
    assets: [
      { name: ASSET_WINDOWS, browser_download_url: WIN_URL },
      { name: ASSET_MACOS, browser_download_url: MAC_URL },
      { name: "SHA256SUMS.txt", browser_download_url: `${BASE}/SHA256SUMS.txt` },
    ],
    ...overrides,
  };
}

function fakeStorage(initial: Record<string, string> = {}): StorageLike & { data: Map<string, string> } {
  const data = new Map(Object.entries(initial));
  return {
    data,
    getItem: (key) => data.get(key) ?? null,
    setItem: (key, value) => void data.set(key, value),
  };
}

const throwingStorage: StorageLike = {
  getItem: () => {
    throw new DOMException("denied", "SecurityError");
  },
  setItem: () => {
    throw new DOMException("denied", "SecurityError");
  },
};

interface FakeCall {
  url: string;
  init: Parameters<FetchLike>[1];
}

function fakeFetch(status: number, body: unknown, headers: Record<string, string> = {}) {
  const calls: FakeCall[] = [];
  const fetch: FetchLike = (url, init) => {
    calls.push({ url, init });
    return Promise.resolve({
      status,
      headers: { get: (name: string) => headers[name.toLowerCase()] ?? null },
      json: () => (body instanceof Error ? Promise.reject(body) : Promise.resolve(body)),
    });
  };
  return { fetch, calls };
}

describe("releasePageUrl", () => {
  it("zeigt auf die Release-Seite des Repos", () => {
    expect(releasePageUrl(REPO)).toBe("https://github.com/fabi-ac/clicker/releases");
  });
});

describe("parseRelease", () => {
  it("liest Tag, Seite und beide Assets", () => {
    expect(parseRelease(rawRelease())).toEqual({
      tag: "v1.2.3",
      pageUrl: "https://github.com/fabi-ac/clicker/releases/tag/v1.2.3",
      windowsUrl: WIN_URL,
      macosUrl: MAC_URL,
    });
  });

  it("setzt fehlende Assets auf null", () => {
    const only = rawRelease({ assets: [{ name: ASSET_MACOS, browser_download_url: MAC_URL }] });
    expect(parseRelease(only)).toMatchObject({ windowsUrl: null, macosUrl: MAC_URL });
    expect(parseRelease(rawRelease({ assets: [] }))).toMatchObject({ windowsUrl: null, macosUrl: null });
    const noAssets = rawRelease();
    delete noAssets["assets"];
    expect(parseRelease(noAssets)).toMatchObject({ windowsUrl: null, macosUrl: null });
  });

  it("verwirft Asset-URLs außerhalb von https://github.com/", () => {
    const evil = (url: string) =>
      parseRelease(rawRelease({ assets: [{ name: ASSET_WINDOWS, browser_download_url: url }] }));
    for (const url of [
      "https://evil.example/fabi-clicker-windows-x64.exe",
      "http://github.com/x/y/releases/download/v1/a.exe",
      "https://github.com.evil.example/a.exe",
      "https://github.com@evil.example/a.exe",
      "javascript:alert(1)",
      "//github.com/a.exe",
      "",
    ]) {
      expect(evil(url)).toMatchObject({ windowsUrl: null });
    }
  });

  it("wählt Assets nur über den exakten Namen", () => {
    const similar = rawRelease({
      assets: [{ name: "fabi-clicker-windows-x64.exe.sig", browser_download_url: `${BASE}/x.sig` }],
    });
    expect(parseRelease(similar)).toMatchObject({ windowsUrl: null });
  });

  it("gibt null zurück bei ungültiger Form oder fremder Release-Seite", () => {
    expect(parseRelease(null)).toBeNull();
    expect(parseRelease("x")).toBeNull();
    expect(parseRelease([])).toBeNull();
    expect(parseRelease({})).toBeNull();
    expect(parseRelease(rawRelease({ tag_name: "" }))).toBeNull();
    expect(parseRelease(rawRelease({ tag_name: 5 }))).toBeNull();
    expect(parseRelease(rawRelease({ html_url: "https://evil.example/r" }))).toBeNull();
    expect(parseRelease(rawRelease({ html_url: 5 }))).toBeNull();
  });
});

describe("classifyResponse", () => {
  it("ordnet Statuscodes zu", () => {
    expect(classifyResponse(200, null)).toBe("ok");
    expect(classifyResponse(403, "0")).toBe("rate-limit");
    expect(classifyResponse(403, "12")).toBe("error");
    expect(classifyResponse(403, null)).toBe("error");
    expect(classifyResponse(429, null)).toBe("rate-limit");
    expect(classifyResponse(429, "0")).toBe("rate-limit");
    expect(classifyResponse(404, null)).toBe("not-found");
    expect(classifyResponse(500, null)).toBe("error");
    expect(classifyResponse(301, null)).toBe("error");
  });
});

describe("loadRelease", () => {
  const T0 = 1_000_000;

  it("lädt ohne Token und ohne Cookies und füllt den Cache", async () => {
    const { fetch, calls } = fakeFetch(200, rawRelease());
    const storage = fakeStorage();
    const result = await loadRelease(REPO, { fetch, storage, now: () => T0 });
    expect(result.kind).toBe("ok");
    expect(calls).toHaveLength(1);
    expect(calls[0]?.url).toBe("https://api.github.com/repos/fabi-ac/clicker/releases/latest");
    expect(calls[0]?.init.headers).toEqual({ Accept: "application/vnd.github+json" });
    expect(calls[0]?.init.credentials).toBe("omit");
    expect([...storage.data.keys()].some((key) => key.includes(REPO))).toBe(true);
  });

  it("nutzt den Cache innerhalb von zehn Minuten", async () => {
    const storage = fakeStorage();
    const first = fakeFetch(200, rawRelease());
    await loadRelease(REPO, { fetch: first.fetch, storage, now: () => T0 });
    const second = fakeFetch(500, {});
    const result = await loadRelease(REPO, {
      fetch: second.fetch,
      storage,
      now: () => T0 + CACHE_TTL_MS - 1,
    });
    expect(second.calls).toHaveLength(0);
    expect(result).toMatchObject({ kind: "ok", release: { tag: "v1.2.3", windowsUrl: WIN_URL } });
  });

  it("lädt nach Ablauf des Caches neu", async () => {
    const storage = fakeStorage();
    await loadRelease(REPO, { fetch: fakeFetch(200, rawRelease()).fetch, storage, now: () => T0 });
    const second = fakeFetch(200, rawRelease({ tag_name: "v1.3.0" }));
    const result = await loadRelease(REPO, { fetch: second.fetch, storage, now: () => T0 + CACHE_TTL_MS });
    expect(second.calls).toHaveLength(1);
    expect(result).toMatchObject({ kind: "ok", release: { tag: "v1.3.0" } });
  });

  it("verwirft einen Cache mit Zeitstempel in der Zukunft", async () => {
    const storage = fakeStorage();
    await loadRelease(REPO, { fetch: fakeFetch(200, rawRelease()).fetch, storage, now: () => T0 + 5000 });
    const second = fakeFetch(200, rawRelease());
    await loadRelease(REPO, { fetch: second.fetch, storage, now: () => T0 });
    expect(second.calls).toHaveLength(1);
  });

  it("lädt neu, wenn der Cache defekt oder manipuliert ist", async () => {
    const key = cacheKey(REPO);
    const bad = [
      "not json",
      "null",
      JSON.stringify({ at: T0 }),
      JSON.stringify({ at: "x", data: rawRelease() }),
      JSON.stringify({ at: T0, data: rawRelease({ html_url: "https://evil.example/" }) }),
      JSON.stringify({
        at: T0,
        data: rawRelease({ assets: [{ name: ASSET_WINDOWS, browser_download_url: "https://evil.example/a.exe" }] }),
      }),
    ];
    for (const value of bad) {
      const storage = fakeStorage({ [key]: value });
      const { fetch, calls } = fakeFetch(200, rawRelease());
      const result = await loadRelease(REPO, { fetch, storage, now: () => T0 + 1 });
      // Eine fremde Asset-URL im Cache wird beim Lesen verworfen, das Release selbst bleibt gültig.
      if (value.includes("evil.example/a.exe")) {
        expect(result.kind === "ok" || result.kind === "no-asset").toBe(true);
        if (result.kind === "ok") expect(result.release.windowsUrl).not.toContain("evil");
        continue;
      }
      expect(calls).toHaveLength(1);
      expect(result.kind).toBe("ok");
    }
  });

  it("trennt den Cache nach Repo", async () => {
    const storage = fakeStorage();
    await loadRelease(REPO, { fetch: fakeFetch(200, rawRelease()).fetch, storage, now: () => T0 });
    const other = fakeFetch(404, {});
    const result = await loadRelease("other/repo", { fetch: other.fetch, storage, now: () => T0 });
    expect(other.calls).toHaveLength(1);
    expect(result.kind).toBe("no-release");
  });

  it("funktioniert mit werfendem oder fehlendem Storage", async () => {
    for (const storage of [throwingStorage, null]) {
      const { fetch } = fakeFetch(200, rawRelease());
      const result = await loadRelease(REPO, { fetch, storage, now: () => T0 });
      expect(result.kind).toBe("ok");
    }
  });

  it("meldet no-asset, wenn kein passendes Asset vorhanden ist", async () => {
    const { fetch } = fakeFetch(200, rawRelease({ assets: [] }));
    const result = await loadRelease(REPO, { fetch, storage: fakeStorage(), now: () => T0 });
    expect(result.kind).toBe("no-asset");
  });

  it("meldet no-asset, wenn nur eine fremde Asset-URL vorhanden ist", async () => {
    const raw = rawRelease({
      assets: [{ name: ASSET_WINDOWS, browser_download_url: "https://evil.example/a.exe" }],
    });
    const result = await loadRelease(REPO, { fetch: fakeFetch(200, raw).fetch, storage: null, now: () => T0 });
    expect(result.kind).toBe("no-asset");
  });

  it("meldet rate-limit bei 403 mit remaining 0 und bei 429", async () => {
    const a = await loadRelease(REPO, {
      fetch: fakeFetch(403, {}, { "x-ratelimit-remaining": "0" }).fetch,
      storage: null,
      now: () => T0,
    });
    expect(a.kind).toBe("rate-limit");
    const b = await loadRelease(REPO, { fetch: fakeFetch(429, {}).fetch, storage: null, now: () => T0 });
    expect(b.kind).toBe("rate-limit");
  });

  it("meldet error bei 403 ohne aufgebrauchtes Kontingent und bei 500", async () => {
    const a = await loadRelease(REPO, {
      fetch: fakeFetch(403, {}, { "x-ratelimit-remaining": "40" }).fetch,
      storage: null,
      now: () => T0,
    });
    expect(a.kind).toBe("error");
    const b = await loadRelease(REPO, { fetch: fakeFetch(500, {}).fetch, storage: null, now: () => T0 });
    expect(b.kind).toBe("error");
  });

  it("meldet no-release bei 404 und cached das nicht", async () => {
    const storage = fakeStorage();
    const result = await loadRelease(REPO, { fetch: fakeFetch(404, {}).fetch, storage, now: () => T0 });
    expect(result.kind).toBe("no-release");
    expect(storage.data.size).toBe(0);
  });

  it("meldet error bei Netzfehler, ungültigem JSON und unbrauchbarer Antwort", async () => {
    const network: FetchLike = () => Promise.reject(new TypeError("Failed to fetch"));
    expect((await loadRelease(REPO, { fetch: network, storage: null, now: () => T0 })).kind).toBe("error");
    const badJson = fakeFetch(200, new SyntaxError("bad"));
    expect((await loadRelease(REPO, { fetch: badJson.fetch, storage: null, now: () => T0 })).kind).toBe("error");
    const junk = fakeFetch(200, { hello: "world" });
    expect((await loadRelease(REPO, { fetch: junk.fetch, storage: null, now: () => T0 })).kind).toBe("error");
  });

  it("cached Fehler nicht", async () => {
    const storage = fakeStorage();
    await loadRelease(REPO, { fetch: fakeFetch(429, {}).fetch, storage, now: () => T0 });
    expect(storage.data.size).toBe(0);
  });
});
```

- [ ] **Step 2: Fehlschlag prüfen**

Run: `pnpm --filter @fabi-clicker/web-widget test`
Expected: FAIL, `./release` lässt sich nicht auflösen.

- [ ] **Step 3: Umsetzen**

`apps/web-widget/src/release.ts`:

```ts
export const ASSET_WINDOWS = "fabi-clicker-windows-x64.exe";
export const ASSET_MACOS = "fabi-clicker-macos-universal.dmg";
export const CACHE_TTL_MS = 10 * 60 * 1000;

const GITHUB_ORIGIN = "https://github.com";
const MAX_TAG_LENGTH = 64;
const REQUEST_TIMEOUT_MS = 10_000;

export interface Release {
  tag: string;
  pageUrl: string;
  windowsUrl: string | null;
  macosUrl: string | null;
}

export type ResponseClass = "ok" | "rate-limit" | "not-found" | "error";

export type LoadResult =
  | { kind: "ok"; release: Release }
  | { kind: "no-asset"; release: Release }
  | { kind: "rate-limit" }
  | { kind: "no-release" }
  | { kind: "error" };

export interface ResponseLike {
  status: number;
  headers: { get(name: string): string | null };
  json(): Promise<unknown>;
}

export interface RequestInitLike {
  headers: Record<string, string>;
  credentials: "omit";
  referrerPolicy: "no-referrer";
  signal?: AbortSignal;
}

export type FetchLike = (url: string, init: RequestInitLike) => Promise<ResponseLike>;

export interface StorageLike {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
}

export interface LoadDeps {
  fetch: FetchLike;
  storage: StorageLike | null;
  now: () => number;
}

export function releasePageUrl(repo: string): string {
  return `${GITHUB_ORIGIN}/${repo}/releases`;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

/** Nur https://github.com/... (Ursprung exakt, keine Zugangsdaten im URL-Teil). */
function githubUrl(value: unknown): string | null {
  if (typeof value !== "string") {
    return null;
  }
  try {
    const url = new URL(value);
    const ok =
      url.origin === GITHUB_ORIGIN && url.username === "" && url.password === "" && value.startsWith(`${GITHUB_ORIGIN}/`);
    return ok ? value : null;
  } catch {
    return null;
  }
}

function assetUrl(assets: unknown, name: string): string | null {
  if (!Array.isArray(assets)) {
    return null;
  }
  for (const asset of assets) {
    if (isRecord(asset) && asset["name"] === name) {
      return githubUrl(asset["browser_download_url"]);
    }
  }
  return null;
}

export function parseRelease(json: unknown): Release | null {
  if (!isRecord(json)) {
    return null;
  }
  const tag = json["tag_name"];
  if (typeof tag !== "string" || tag === "" || tag.length > MAX_TAG_LENGTH) {
    return null;
  }
  const pageUrl = githubUrl(json["html_url"]);
  if (pageUrl === null) {
    return null;
  }
  const assets = json["assets"];
  return {
    tag,
    pageUrl,
    windowsUrl: assetUrl(assets, ASSET_WINDOWS),
    macosUrl: assetUrl(assets, ASSET_MACOS),
  };
}

export function classifyResponse(status: number, remainingHeader: string | null): ResponseClass {
  if (status >= 200 && status < 300) {
    return "ok";
  }
  if (status === 429 || (status === 403 && remainingHeader === "0")) {
    return "rate-limit";
  }
  if (status === 404) {
    return "not-found";
  }
  return "error";
}

export function cacheKey(repo: string): string {
  return `fabi-clicker:release:${repo}`;
}

/** Cache im Format der GitHub-Antwort, damit beim Lesen derselbe Parser prüft. */
function toRaw(release: Release): Record<string, unknown> {
  const assets: Record<string, string>[] = [];
  if (release.windowsUrl !== null) {
    assets.push({ name: ASSET_WINDOWS, browser_download_url: release.windowsUrl });
  }
  if (release.macosUrl !== null) {
    assets.push({ name: ASSET_MACOS, browser_download_url: release.macosUrl });
  }
  return { tag_name: release.tag, html_url: release.pageUrl, assets };
}

function readCache(repo: string, deps: LoadDeps): Release | null {
  if (deps.storage === null) {
    return null;
  }
  try {
    const text = deps.storage.getItem(cacheKey(repo));
    if (text === null) {
      return null;
    }
    const entry: unknown = JSON.parse(text);
    if (!isRecord(entry) || typeof entry["at"] !== "number") {
      return null;
    }
    const age = deps.now() - entry["at"];
    if (!(age >= 0 && age < CACHE_TTL_MS)) {
      return null;
    }
    return parseRelease(entry["data"]);
  } catch {
    return null;
  }
}

function writeCache(repo: string, release: Release, deps: LoadDeps): void {
  try {
    deps.storage?.setItem(cacheKey(repo), JSON.stringify({ at: deps.now(), data: toRaw(release) }));
  } catch {
    // Zugriff verweigert oder Kontingent voll: ohne Cache weiterarbeiten.
  }
}

function toResult(release: Release): LoadResult {
  return release.windowsUrl === null && release.macosUrl === null
    ? { kind: "no-asset", release }
    : { kind: "ok", release };
}

export async function loadRelease(repo: string, deps: LoadDeps): Promise<LoadResult> {
  const cached = readCache(repo, deps);
  if (cached !== null) {
    return toResult(cached);
  }
  try {
    const init: RequestInitLike = {
      headers: { Accept: "application/vnd.github+json" },
      credentials: "omit",
      referrerPolicy: "no-referrer",
    };
    if (typeof AbortSignal !== "undefined" && typeof AbortSignal.timeout === "function") {
      init.signal = AbortSignal.timeout(REQUEST_TIMEOUT_MS);
    }
    const response = await deps.fetch(`https://api.github.com/repos/${repo}/releases/latest`, init);
    const verdict = classifyResponse(response.status, response.headers.get("x-ratelimit-remaining"));
    if (verdict === "rate-limit") {
      return { kind: "rate-limit" };
    }
    if (verdict === "not-found") {
      return { kind: "no-release" };
    }
    if (verdict === "error") {
      return { kind: "error" };
    }
    const release = parseRelease(await response.json());
    if (release === null) {
      return { kind: "error" };
    }
    writeCache(repo, release, deps);
    return toResult(release);
  } catch {
    return { kind: "error" };
  }
}
```

- [ ] **Step 4: Tests, Typecheck, Lint, Commit**

Run: `pnpm --filter @fabi-clicker/web-widget test && pnpm --filter @fabi-clicker/web-widget typecheck && pnpm lint`
Expected: alle Tests grün, keine Fehler.

```bash
git add apps/web-widget/src/release.ts apps/web-widget/src/release.test.ts
git commit -m "feat(widget): Release-Abruf mit Rate-Limit, Cache und geprüften Links" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"
```

---

### Task 3: CPS-Berechnung

**Files:**
- Create: `apps/web-widget/src/cps.ts`, `cps.test.ts`

**Interfaces:**
- Produces: `TEST_MS` (5000), `LIVE_WINDOW_MS` (1000), `acceptsClick(stamps, at)`, `liveCps(stamps, now)`, `finalCps(stamps)`, `remainingMs(stamps, now)`, `isFinished(stamps, now)`. Zeitstempel in Millisekunden auf der Zeitbasis von `performance.now()`.

- [ ] **Step 1: Fehlschlagenden Test schreiben**

`apps/web-widget/src/cps.test.ts`:

```ts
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
```

- [ ] **Step 2: Fehlschlag prüfen**

Run: `pnpm --filter @fabi-clicker/web-widget test`
Expected: FAIL, `./cps` lässt sich nicht auflösen.

- [ ] **Step 3: Umsetzen**

`apps/web-widget/src/cps.ts`:

```ts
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
```

- [ ] **Step 4: Tests, Typecheck, Lint, Commit**

Run: `pnpm --filter @fabi-clicker/web-widget test && pnpm --filter @fabi-clicker/web-widget typecheck && pnpm lint`
Expected: alle Tests grün, keine Fehler.

```bash
git add apps/web-widget/src/cps.ts apps/web-widget/src/cps.test.ts
git commit -m "feat(widget): CPS-Berechnung aus Zeitstempeln" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"
```

---

### Task 4: Vorschau-Zustände, Ansichten, Stil und Einstieg

**Files:**
- Create: `apps/web-widget/src/mock.ts`, `mock.test.ts`, `dom.ts`, `view-downloads.ts`, `view-tester.ts`
- Create: `apps/web-widget/src/fonts/` (vier woff2), `apps/web-widget/src/assets/mark.png`, `apps/web-widget/public/licenses/` (vier Lizenztexte)
- Modify: `apps/web-widget/index.html`, `apps/web-widget/src/main.ts`, `apps/web-widget/src/style.css`

**Interfaces:**
- Consumes: alles aus Task 1 bis 3, `parseRepo` aus `repo.ts`.
- Produces: `mockState(value, repo): DownloadState | null`, `mockOs(value): Os | null`, `DownloadState = LoadResult | { kind: "loading" }`, `renderDownloads(root, state, os, t, repo)`, `mountTester(root, t, lang)`.

- [ ] **Step 1: Fehlschlagenden Test schreiben**

`apps/web-widget/src/mock.test.ts`:

```ts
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
```

- [ ] **Step 2: Fehlschlag prüfen**

Run: `pnpm --filter @fabi-clicker/web-widget test`
Expected: FAIL, `./mock` lässt sich nicht auflösen.

- [ ] **Step 3: Schriften, Logo und Lizenztexte aus der Desktop-App übernehmen**

```bash
mkdir -p apps/web-widget/src/fonts apps/web-widget/src/assets apps/web-widget/public/licenses
cp apps/desktop/src/fonts/*.woff2 apps/web-widget/src/fonts/
cp apps/desktop/src/assets/mark.png apps/web-widget/src/assets/
cp apps/desktop/public/licenses/OFL-*.txt apps/web-widget/public/licenses/
```

Expected: vier `woff2`, ein `png`, vier Lizenztexte.

- [ ] **Step 4: Umsetzen**

`apps/web-widget/src/mock.ts`:

```ts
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
```

`apps/web-widget/src/dom.ts`:

```ts
import { releasePageUrl } from "./release";
import type { Texts } from "./i18n";

/** Erzeugt ein Element mit Klasse und Text. Nur `textContent`, nie `innerHTML`. */
export function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  className?: string,
  text?: string,
): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  if (className !== undefined) {
    node.className = className;
  }
  if (text !== undefined) {
    node.textContent = text;
  }
  return node;
}

/** Link auf eine externe Seite. Im iframe immer in neuem Tab, sonst blockiert GitHub das Einbetten. */
export function externalLink(href: string, label: string, hiddenNote: string, className?: string): HTMLAnchorElement {
  const link = el("a", className);
  link.href = href;
  link.target = "_blank";
  link.rel = "noopener";
  link.append(label);
  const note = el("span", "sr-only", ` (${hiddenNote})`);
  link.append(note);
  return link;
}

export function releaseLink(t: Texts, repo: string, href?: string): HTMLAnchorElement {
  return externalLink(href ?? releasePageUrl(repo), t.releasePage, t.externalLink, "text-link");
}
```

`apps/web-widget/src/view-downloads.ts`:

```ts
import { el, externalLink, releaseLink } from "./dom";
import { format, type Texts } from "./i18n";
import type { DownloadState } from "./mock";
import type { Os } from "./os";
import type { Release } from "./release";

interface Choice {
  os: Exclude<Os, "unknown">;
  url: string | null;
  label: string;
}

function downloadItem(choice: Choice, highlighted: boolean, release: Release, t: Texts): HTMLElement {
  const item = el("div", "download");
  const available = choice.url !== null;
  const className = highlighted && available ? "btn btn-red btn-big" : "btn btn-big";
  item.append(externalLink(choice.url ?? release.pageUrl, choice.label, t.externalLink, className));
  if (!available) {
    item.append(el("p", "caption caption-error", t.fileMissing));
  } else if (highlighted) {
    item.append(el("p", "caption caption-active", t.matchesSystem));
  }
  return item;
}

function renderRelease(root: HTMLElement, release: Release, os: Os, t: Texts): void {
  root.append(el("p", "version", format(t.version, { tag: release.tag })));
  const grid = el("div", "download-grid");
  grid.append(
    downloadItem({ os: "windows", url: release.windowsUrl, label: t.downloadWindows }, os === "windows", release, t),
    downloadItem({ os: "macos", url: release.macosUrl, label: t.downloadMacos }, os === "macos", release, t),
  );
  root.append(grid);
  if (os === "unknown") {
    root.append(el("p", "notice", t.desktopOnly));
  }
}

function statusText(state: Exclude<DownloadState, { kind: "ok" } | { kind: "loading" }>, t: Texts): string {
  switch (state.kind) {
    case "no-asset":
      return t.noAsset;
    case "rate-limit":
      return t.rateLimit;
    case "no-release":
      return t.noRelease;
    case "error":
      return t.error;
  }
}

/** Ersetzt den Inhalt von `root` durch die Darstellung des Zustands. */
export function renderDownloads(root: HTMLElement, state: DownloadState, os: Os, t: Texts, repo: string): void {
  root.replaceChildren(el("h2", "section-title", t.downloadsTitle));
  root.setAttribute("aria-busy", state.kind === "loading" ? "true" : "false");
  switch (state.kind) {
    case "loading":
      root.append(el("p", "status", t.loading));
      return;
    case "ok":
      renderRelease(root, state.release, os, t);
      return;
    case "no-asset":
      root.append(el("p", "status status-hint", statusText(state, t)));
      if (os === "unknown") {
        root.append(el("p", "notice", t.desktopOnly));
      }
      root.append(releaseLink(t, repo, state.release.pageUrl));
      return;
    default:
      root.append(el("p", state.kind === "error" ? "status status-error" : "status status-hint", statusText(state, t)));
      if (os === "unknown") {
        root.append(el("p", "notice", t.desktopOnly));
      }
      root.append(releaseLink(t, repo));
  }
}
```

`apps/web-widget/src/view-tester.ts`:

```ts
import { acceptsClick, finalCps, isFinished, liveCps, remainingMs, TEST_MS } from "./cps";
import { el } from "./dom";
import { format, type Lang, type Texts } from "./i18n";

/** Baut den CPS-Tester in `root`. Gezählt wird nur `pointerdown` der primären Maustaste. */
export function mountTester(root: HTMLElement, t: Texts, lang: Lang): void {
  const oneDecimal = new Intl.NumberFormat(lang, { minimumFractionDigits: 1, maximumFractionDigits: 1 });
  const integer = new Intl.NumberFormat(lang, { maximumFractionDigits: 0 });

  const pad = el("div", "pad");
  pad.setAttribute("role", "group");
  pad.setAttribute("aria-label", t.padLabel);
  const padState = el("span", "pad-state");
  const value = el("span", "cps-value");
  const unit = el("span", "cps-unit", t.cpsLabel);
  value.setAttribute("aria-hidden", "true");
  pad.append(padState, value, unit);

  const progress = el("progress", "time-bar");
  progress.max = TEST_MS;
  progress.setAttribute("aria-hidden", "true");
  const timeLeft = el("p", "time-left");
  timeLeft.setAttribute("aria-hidden", "true");
  const result = el("p", "result");
  result.setAttribute("aria-live", "polite");
  const hint = el("p", "hint", t.testHint);
  const reset = el("button", "btn", t.reset);
  reset.type = "button";

  root.append(el("h2", "section-title", t.testerTitle), pad, progress, timeLeft, result, hint, reset);

  let stamps: number[] = [];
  let frame = 0;
  let timer = 0;

  function render(now: number): void {
    const finished = isFinished(stamps, now);
    const state = stamps.length === 0 ? "idle" : finished ? "done" : "running";
    pad.dataset["state"] = state;
    padState.textContent = state === "idle" ? t.padIdle : state === "running" ? t.padRunning : t.padDone;
    value.textContent = finished ? oneDecimal.format(finalCps(stamps)) : integer.format(liveCps(stamps, now));
    const left = remainingMs(stamps, now);
    progress.value = TEST_MS - left;
    timeLeft.textContent = format(t.timeLeft, { s: oneDecimal.format(left / 1000) });
    result.textContent = finished
      ? format(t.resultText, { cps: oneDecimal.format(finalCps(stamps)), n: String(stamps.length) })
      : "";
  }

  // Die Anzeige läuft nur während des Tests per requestAnimationFrame.
  function tick(): void {
    const now = performance.now();
    render(now);
    frame = isFinished(stamps, now) ? 0 : requestAnimationFrame(tick);
  }

  pad.addEventListener("pointerdown", (event) => {
    if (!event.isTrusted || event.button !== 0 || !event.isPrimary) {
      return;
    }
    const at = event.timeStamp;
    if (!acceptsClick(stamps, at)) {
      return;
    }
    stamps.push(at);
    if (stamps.length === 1) {
      frame = requestAnimationFrame(tick);
      // Rückfall, falls der Browser requestAnimationFrame drosselt (Tab im Hintergrund):
      // das Ergebnis erscheint trotzdem rechtzeitig zum Testende.
      timer = window.setTimeout(() => render(performance.now()), TEST_MS + 30);
    }
    render(Math.max(at, performance.now()));
  });

  reset.addEventListener("click", () => {
    cancelAnimationFrame(frame);
    window.clearTimeout(timer);
    frame = 0;
    stamps = [];
    render(performance.now());
  });

  render(performance.now());
}
```

`apps/web-widget/src/main.ts`:

```ts
import { el } from "./dom";
import { pickLang, texts } from "./i18n";
import { mockOs, mockState, type DownloadState } from "./mock";
import { detectOs, type Os } from "./os";
import { loadRelease, type StorageLike } from "./release";
import { parseRepo } from "./repo";
import { renderDownloads } from "./view-downloads";
import { mountTester } from "./view-tester";

interface NavigatorWithHints extends Navigator {
  userAgentData?: { platform?: string };
}

/** Zugriff auf sessionStorage kann im iframe schon beim Lesen der Eigenschaft werfen. */
function safeSessionStorage(): StorageLike | null {
  try {
    return window.sessionStorage;
  } catch {
    return null;
  }
}

function start(app: HTMLElement): void {
  const params = new URLSearchParams(location.search);
  const repo = parseRepo(params.get("repo"));
  const lang = pickLang(params.get("lang"), navigator.language);
  const t = texts(lang);
  const nav: NavigatorWithHints = navigator;
  const os: Os =
    mockOs(params.get("os")) ??
    detectOs({
      platform: nav.userAgentData?.platform,
      userAgent: navigator.userAgent,
      maxTouchPoints: navigator.maxTouchPoints,
    });

  document.documentElement.lang = lang;
  document.title = t.htmlTitle;

  const header = el("header", "brand");
  header.append(el("span", "logo"), el("h1", "wordmark", "fabi.ac"), el("span", "wordmark-sub", "Clicker"));
  const downloads = el("section", "panel");
  downloads.setAttribute("aria-live", "polite");
  const tester = el("section", "panel");
  app.append(header, downloads, tester);

  mountTester(tester, t, lang);

  const mocked = mockState(params.get("mock"), repo);
  const show = (state: DownloadState): void => renderDownloads(downloads, state, os, t, repo);
  if (mocked !== null) {
    show(mocked);
    return;
  }
  show({ kind: "loading" });
  void loadRelease(repo, {
    fetch: (url, init) => fetch(url, init),
    storage: safeSessionStorage(),
    now: () => Date.now(),
  }).then(show);
}

const app = document.querySelector<HTMLElement>("#app");
if (app) {
  start(app);
}
```

`apps/web-widget/src/style.css`:

```css
/* Schriften der Website fabi.ac (alle OFL, Lizenztexte in public/licenses). ?no-inline hält auch
   die kleine Monocraft-Datei als eigene Datei, weil die CSP data: für Schriften verbietet. */
@font-face {
  font-family: Commissioner;
  src: url("./fonts/body.woff2?no-inline") format("woff2");
  font-weight: 400 700;
  font-display: swap;
}
@font-face {
  font-family: "Source Code Pro";
  src: url("./fonts/mono.woff2?no-inline") format("woff2");
  font-weight: 200 900;
  font-display: swap;
}
@font-face {
  font-family: Silkscreen;
  src: url("./fonts/pixel.woff2?no-inline") format("woff2");
  font-weight: 700;
  font-display: swap;
}
@font-face {
  font-family: Monocraft;
  src: url("./fonts/brand.woff2?no-inline") format("woff2");
  font-weight: 400;
  font-display: swap;
  unicode-range: U+2E, U+61-63, U+66, U+69;
}

:root {
  color-scheme: dark;
  --base: #101013;
  --panel: #1b1b20;
  --line: #35353d;
  --text: #fafafd;
  --light: #bcbcc7;
  --red: #ff4557;
  --red-button: #d62940;
  --red-edge: #ed3a4e;
  --button: #28282f;
  --button-edge: #43434c;
  --active: #55dfaa;
  --error: #ff7180;
  --hint: #e6c286;
  --focus: #ffc454;

  --font-sans: Commissioner, system-ui, sans-serif;
  --font-mono: "Source Code Pro", ui-monospace, monospace;
  --font-pixel: Silkscreen, ui-monospace, monospace;
  --font-brand: Monocraft, "Source Code Pro", ui-monospace, monospace;
}

*,
*::before,
*::after {
  box-sizing: border-box;
  border-radius: 0;
}

html {
  -webkit-text-size-adjust: 100%;
  text-size-adjust: 100%;
}

body {
  margin: 0;
  background: var(--base);
  color: var(--text);
  font: 15px/1.5 var(--font-sans);
  -webkit-font-smoothing: antialiased;
  overflow-wrap: anywhere;
}

:focus-visible {
  outline: 3px solid var(--focus);
  outline-offset: 2px;
}

.sr-only {
  position: absolute;
  width: 1px;
  height: 1px;
  margin: -1px;
  padding: 0;
  overflow: hidden;
  clip-path: inset(50%);
  white-space: nowrap;
  border: 0;
}

.app {
  display: grid;
  gap: 16px;
  max-width: 720px;
  margin: 0 auto;
  padding: 12px 12px 20px;
}

.brand {
  display: flex;
  align-items: center;
  gap: 8px;
}
.logo {
  flex: none;
  width: 28px;
  height: 28px;
  background: url("./assets/mark.png") center / contain no-repeat;
  image-rendering: pixelated;
}
.wordmark {
  margin: 0;
  font: 400 18px/1 var(--font-brand);
}
.wordmark-sub {
  color: var(--light);
  font: 700 11px/1 var(--font-pixel);
  text-transform: uppercase;
}

.panel {
  min-width: 0;
  padding: 14px 12px;
  background: var(--panel);
  border: 2px solid var(--line);
}
.section-title {
  margin: 0 0 12px;
  color: var(--light);
  font: 700 12px/1.3 var(--font-pixel);
  letter-spacing: 0.04em;
  text-transform: uppercase;
}

p {
  margin: 0;
}
.version {
  margin-bottom: 12px;
  font: 400 14px/1.4 var(--font-mono);
}
.status {
  margin-bottom: 10px;
}
.status-error {
  color: var(--error);
}
.status-hint,
.notice {
  color: var(--hint);
}
.notice {
  margin-top: 12px;
  font-size: 14px;
}
.hint {
  margin: 10px 0 14px;
  color: var(--light);
  font-size: 13px;
}
.text-link {
  display: inline-block;
  margin-top: 12px;
  color: var(--text);
  text-decoration: underline;
  text-underline-offset: 3px;
}
.text-link:hover {
  color: var(--red);
}

/* Downloads */
.download-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 210px), 1fr));
  gap: 14px;
}
.download {
  min-width: 0;
}
.caption {
  margin-top: 8px;
  font: 400 12px/1.3 var(--font-mono);
}
.caption-active {
  color: var(--active);
}
.caption-error {
  color: var(--error);
}

/* Knöpfe wie auf der Website: harte Kanten, gedrückt 2 px nach unten. */
.btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  min-height: 36px;
  padding: 4px 12px;
  background: var(--button);
  border: 2px solid var(--button-edge);
  box-shadow:
    inset 0 2px #ffffff10,
    inset 0 -4px #19191e,
    0 3px #09090c;
  color: var(--text);
  font: 700 12px/1.3 var(--font-pixel);
  text-align: center;
  text-decoration: none;
  text-transform: uppercase;
  text-shadow: 1px 2px #0005;
  letter-spacing: -0.025em;
  cursor: pointer;
}
.btn:hover {
  background: #393940;
  border-color: #62626a;
}
.btn:active {
  transform: translateY(2px);
}
.btn-red {
  background: var(--red-button);
  border-color: var(--red-edge);
  box-shadow:
    inset 0 2px #ff5b6b,
    inset 0 -4px #99172a,
    0 3px #470d16;
}
.btn-red:hover {
  background: #e23449;
  border-color: #ff6574;
}
.btn-big {
  width: 100%;
  min-height: 48px;
  font-size: 14px;
}

/* CPS-Tester */
.pad {
  display: grid;
  place-items: center;
  align-content: center;
  gap: 2px;
  min-height: 190px;
  padding: 16px 8px;
  background: var(--base);
  border: 2px solid var(--button-edge);
  box-shadow: 0 3px #09090c;
  text-align: center;
  cursor: pointer;
  user-select: none;
  -webkit-user-select: none;
  -webkit-tap-highlight-color: transparent;
  touch-action: manipulation;
}
.pad:active {
  transform: translateY(2px);
  background: #17171b;
}
.pad[data-state="running"] {
  border-color: var(--red-edge);
}
.pad[data-state="done"] {
  border-color: var(--active);
  cursor: default;
}
.pad[data-state="done"]:active {
  transform: none;
  background: var(--base);
}
.pad-state {
  color: var(--light);
  font: 700 12px/1.3 var(--font-pixel);
  text-transform: uppercase;
}
.cps-value {
  font: 700 clamp(52px, 18vw, 96px) / 1.1 var(--font-mono);
  font-variant-numeric: tabular-nums;
  color: var(--text);
}
.pad[data-state="done"] .cps-value {
  color: var(--active);
}
.cps-unit {
  color: var(--light);
  font: 400 12px/1.3 var(--font-mono);
}
.time-bar {
  display: block;
  width: 100%;
  height: 12px;
  margin-top: 14px;
  appearance: none;
  background: var(--base);
  border: 2px solid var(--line);
  color: var(--red);
}
.time-bar::-webkit-progress-bar {
  background: var(--base);
}
.time-bar::-webkit-progress-value {
  background: var(--red);
}
.time-bar::-moz-progress-bar {
  background: var(--red);
}
.time-left {
  margin-top: 8px;
  color: var(--light);
  font: 400 13px/1.3 var(--font-mono);
  font-variant-numeric: tabular-nums;
}
.result {
  min-height: 1.5em;
  margin-top: 8px;
  color: var(--active);
  font: 700 15px/1.4 var(--font-mono);
}
.result:not(:empty) {
  animation: pop 0.25s ease-out;
}
@keyframes pop {
  from {
    opacity: 0;
    transform: translateY(4px);
  }
}

@media (min-width: 480px) {
  .app {
    gap: 20px;
    padding: 16px 16px 24px;
  }
  .panel {
    padding: 18px 18px 20px;
  }
}

@media (prefers-reduced-motion: reduce) {
  *,
  *::before,
  *::after {
    animation: none !important;
    transition: none !important;
  }
  .btn:active,
  .pad:active {
    transform: none;
  }
}
```

`apps/web-widget/index.html`:

```html
<!doctype html>
<html lang="de">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <meta name="color-scheme" content="dark" />
    <meta
      http-equiv="Content-Security-Policy"
      content="default-src 'self'; connect-src https://api.github.com; img-src 'self' data:; style-src 'self'; font-src 'self'; base-uri 'none'"
    />
    <title>fabi.ac Clicker</title>
    <link rel="stylesheet" href="/src/style.css" />
  </head>
  <body>
    <main id="app" class="app"></main>
    <script type="module" src="/src/main.ts"></script>
  </body>
</html>
```

- [ ] **Step 5: Prüfungen**

Run: `pnpm check:ts`
Expected: Typecheck und Lint ohne Fehler, `Tests  50 passed (50)` im Widget-Paket, beide Builds grün.

Run: `grep -c "data:font" apps/web-widget/dist/assets/*.css; grep -c "<style\|style=" apps/web-widget/dist/index.html`
Expected: beide `0` (die CSP erlaubt weder eingebettete Schriften noch Inline-Styles).

- [ ] **Step 6: Commit**

```bash
git add apps/web-widget/src apps/web-widget/public apps/web-widget/index.html
git commit -m "feat(widget): Downloads, CPS-Tester und Vorschau-Zustände" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"
```

---

### Task 5: Prüfung im Browser und Doku

**Files:**
- Modify: `README.md`, `CLAUDE.md`

- [ ] **Step 1: Screenshots der Zustände ansehen**

Vorschau starten (`pnpm --filter @fabi-clicker/web-widget exec vite preview --port 4174`, eigenen Prozess danach per PID beenden; ist der Port belegt, einen anderen nehmen und fremde Prozesse nicht beenden). Je Zustand ein Bild in 280, 360 und 720 px Breite: `?mock=ok` mit `&os=windows`, `macos` und `unknown`, dazu `no-asset`, `rate-limit`, `no-release`, `error`, `loading`, jeweils `&lang=de` und `&lang=en`. Headless-Chrome ignoriert Fenster unter etwa 500 px Breite, deshalb schmale Breiten in einem iframe rendern.

Expected je Bild: kein horizontaler Scroll, kein abgeschnittener Text, in jedem Fehlerzustand ein Link zur Release-Seite, bei `os=unknown` kein hervorgehobener Button und der Hinweis auf das Desktop-Programm. Die Bilder wirklich ansehen.

- [ ] **Step 2: CPS-Test von Hand**

Im Browser mit `?mock=ok`:

| Nr. | Schritt | Erwartet |
|---|---|---|
| B1 | Auf die Klickfläche klicken, 5 Sekunden weiterklicken | Start beim ersten Klick, Live-Wert und Restzeit laufen, danach Endergebnis mit einer Nachkommastelle und Klickzahl |
| B2 | Nach Ablauf weiterklicken | Ergebnis ändert sich nicht |
| B3 | Zurücksetzen, dann Tab auf die Klickfläche und Enter oder Leertaste halten | nichts zählt |
| B4 | Rechtsklick auf die Klickfläche | zählt nicht |
| B5 | In der Konsole `document.querySelector(".pad").dispatchEvent(new PointerEvent("pointerdown", { button: 0, isPrimary: true }))` | zählt nicht |
| B6 | System auf „Bewegung reduzieren“, Test wiederholen | Inhalt bleibt sichtbar, Ergebnis erscheint |
| B7 | Seite in ein iframe mit 320 px Breite einbetten | passt ohne horizontalen Scroll |

Nicht ausgeführte Zeilen im Abschluss als ungeprüft nennen.

- [ ] **Step 3: Doku nachziehen**

`README.md`: Abschnitt „Stand“ (Widget fertig, Release-Workflow fehlt). Neuer Abschnitt „Widget einbetten“ mit dem iframe-Beispiel (Adresse der GitHub-Pages-Seite als Platzhalter `https://<owner>.github.io/<repo>/`, weil Pages noch nicht aktiv ist), den Parametern `repo` und `lang`, einer empfohlenen Mindesthöhe und dem Hinweis, dass die einbettende Seite `frame-src` für diese Adresse erlauben muss. Dazu die Vorschau mit `?mock=` und `&os=`.

`CLAUDE.md`, „Offene Punkte“: nicht geprüft sind Safari, Firefox, Touch, Screenreader, der Erfolgsfall gegen ein echtes Release und GitHub Pages. Der Hinweistext nennt nur die Maus, ein primärer Touch- oder Stift-Kontakt zählt technisch ebenfalls.

- [ ] **Step 4: Commit**

```bash
git add README.md CLAUDE.md
git commit -m "docs: Widget einbetten, Stand nach Etappe 5" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"
```
