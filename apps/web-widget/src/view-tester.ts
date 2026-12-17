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
    const at = performance.now();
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
    render(at);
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
