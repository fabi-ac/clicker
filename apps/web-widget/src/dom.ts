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
