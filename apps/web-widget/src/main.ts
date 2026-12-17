import { el } from "./dom";
import { pickLang, texts } from "./i18n";
import { mockOs, mockState, type DownloadState } from "./mock";
import { detectOs, type Os } from "./os";
import { loadRelease, type StorageLike } from "./release";
import { configuredRepo } from "./repo";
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
  const repo = configuredRepo(import.meta.env.VITE_REPO);
  // Die Vorschau-Parameter gibt es nur im Dev-Server. Im Build entfällt der Zweig.
  const preview = import.meta.env.DEV;
  const lang = pickLang(params.get("lang"), navigator.language);
  const t = texts(lang);
  const nav: NavigatorWithHints = navigator;
  const os: Os =
    (preview ? mockOs(params.get("os")) : null) ??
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

  const mocked = preview ? mockState(params.get("mock"), repo) : null;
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
