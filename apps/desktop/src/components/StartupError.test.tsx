import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { de } from "../i18n/de";
import { en } from "../i18n/en";
import { StartupError } from "./StartupError";

describe("StartupError", () => {
  it("nennt den Fehler und bietet einen neuen Versuch an", () => {
    const html = renderToStaticMarkup(<StartupError t={de} onRetry={() => undefined} />);
    expect(html).toContain(de.startFailed);
    expect(html).toContain(`<button`);
    expect(html).toContain(de.retry);
    expect(html).toContain('role="alert"');
  });

  it("hat den Text auch auf Englisch", () => {
    const html = renderToStaticMarkup(<StartupError t={en} onRetry={() => undefined} />);
    expect(html).toContain(en.startFailed);
    expect(html).toContain(en.retry);
  });
});
