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

/**
 * Nur https://github.com/... (Ursprung exakt, keine Zugangsdaten im URL-Teil). Mit `repo`
 * zusätzlich nur Adressen unterhalb dieses Repos, Groß- und Kleinschreibung egal.
 */
function githubUrl(value: unknown, repo?: string): string | null {
  if (typeof value !== "string") {
    return null;
  }
  try {
    const url = new URL(value);
    const ok =
      url.origin === GITHUB_ORIGIN && url.username === "" && url.password === "" && value.startsWith(`${GITHUB_ORIGIN}/`);
    const inRepo =
      repo === undefined || value.toLowerCase().startsWith(`${GITHUB_ORIGIN}/${repo.toLowerCase()}/`);
    return ok && inRepo ? value : null;
  } catch {
    return null;
  }
}

function assetUrl(assets: unknown, name: string, repo?: string): string | null {
  if (!Array.isArray(assets)) {
    return null;
  }
  for (const asset of assets) {
    if (isRecord(asset) && asset["name"] === name) {
      return githubUrl(asset["browser_download_url"], repo);
    }
  }
  return null;
}

/** Mit `repo` gelten nur Adressen aus diesem Repo. */
export function parseRelease(json: unknown, repo?: string): Release | null {
  if (!isRecord(json)) {
    return null;
  }
  const tag = json["tag_name"];
  if (typeof tag !== "string" || tag === "" || tag.length > MAX_TAG_LENGTH) {
    return null;
  }
  const pageUrl = githubUrl(json["html_url"], repo);
  if (pageUrl === null) {
    return null;
  }
  const assets = json["assets"];
  return {
    tag,
    pageUrl,
    windowsUrl: assetUrl(assets, ASSET_WINDOWS, repo),
    macosUrl: assetUrl(assets, ASSET_MACOS, repo),
  };
}

/** `retryAfterHeader` kennzeichnet das sekundäre Limit von GitHub, das auch als 403 kommt. */
export function classifyResponse(
  status: number,
  remainingHeader: string | null,
  retryAfterHeader: string | null = null,
): ResponseClass {
  if (status >= 200 && status < 300) {
    return "ok";
  }
  if (status === 429 || (status === 403 && (remainingHeader === "0" || retryAfterHeader !== null))) {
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
    return parseRelease(entry["data"], repo);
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
  const abort = new AbortController();
  const timeout = setTimeout(() => abort.abort(), REQUEST_TIMEOUT_MS);
  try {
    const init: RequestInitLike = {
      headers: { Accept: "application/vnd.github+json" },
      credentials: "omit",
      referrerPolicy: "no-referrer",
      signal: abort.signal,
    };
    const response = await deps.fetch(`https://api.github.com/repos/${repo}/releases/latest`, init);
    const verdict = classifyResponse(
      response.status,
      response.headers.get("x-ratelimit-remaining"),
      response.headers.get("retry-after"),
    );
    if (verdict === "rate-limit") {
      return { kind: "rate-limit" };
    }
    if (verdict === "not-found") {
      return { kind: "no-release" };
    }
    if (verdict === "error") {
      return { kind: "error" };
    }
    const release = parseRelease(await response.json(), repo);
    if (release === null) {
      return { kind: "error" };
    }
    writeCache(repo, release, deps);
    return toResult(release);
  } catch {
    return { kind: "error" };
  } finally {
    clearTimeout(timeout);
  }
}
