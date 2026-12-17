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
      root.append(el("p", "status", t.loading), releaseLink(t, repo));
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
