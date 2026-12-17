import { describe, expect, it, vi } from "vitest";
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

describe("Bindung an das Repo", () => {
  const foreign = "https://github.com/someone-else/clicker/releases/download/v1.2.3";

  it("verwirft Downloads, die aus einem anderen Repo stammen", () => {
    const raw = rawRelease({
      assets: [
        { name: ASSET_WINDOWS, browser_download_url: `${foreign}/${ASSET_WINDOWS}` },
        { name: ASSET_MACOS, browser_download_url: MAC_URL },
      ],
    });
    expect(parseRelease(raw, REPO)).toMatchObject({ windowsUrl: null, macosUrl: MAC_URL });
  });

  it("verwirft ein Release, dessen Seite zu einem anderen Repo gehört", () => {
    const raw = rawRelease({ html_url: "https://github.com/someone-else/clicker/releases/tag/v1.2.3" });
    expect(parseRelease(raw, REPO)).toBeNull();
  });

  it("lässt sich nicht durch ein Repo täuschen, dessen Name nur gleich beginnt", () => {
    const raw = rawRelease({ html_url: "https://github.com/fabi-ac/clicker-fake/releases/tag/v1.2.3" });
    expect(parseRelease(raw, REPO)).toBeNull();
  });

  it("nimmt abweichende Groß- und Kleinschreibung des Repos an", () => {
    expect(parseRelease(rawRelease(), "Fabi-AC/Clicker")).toMatchObject({ windowsUrl: WIN_URL });
  });
});

describe("sekundäres Rate-Limit", () => {
  it("wertet 403 mit retry-after als Rate-Limit", () => {
    expect(classifyResponse(403, "12", "60")).toBe("rate-limit");
    expect(classifyResponse(403, null, "60")).toBe("rate-limit");
    expect(classifyResponse(403, null, null)).toBe("error");
  });
});

describe("Zeitlimit", () => {
  it("bricht einen hängenden Abruf nach zehn Sekunden mit Fehler ab", async () => {
    vi.useFakeTimers();
    try {
      const hanging: FetchLike = (_url, init) =>
        new Promise((_resolve, reject) => {
          init.signal?.addEventListener("abort", () => reject(new Error("aborted")));
        });
      const pending = loadRelease(REPO, { fetch: hanging, storage: null, now: () => 0 });
      await vi.advanceTimersByTimeAsync(10_000);
      await expect(pending).resolves.toEqual({ kind: "error" });
    } finally {
      vi.useRealTimers();
    }
  });
});
