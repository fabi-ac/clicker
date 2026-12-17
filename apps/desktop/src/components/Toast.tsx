import type { Notice } from "../useClicker";
import { errorText, type Texts } from "../i18n";

/** Kurze Meldung, die über der Sprachzeile liegt. Der Bereich bleibt im DOM, damit Screenreader sie vorlesen. */
export function Toast({ notice, t }: { notice: Notice | null; t: Texts }) {
  return (
    <div role="status" aria-live="polite" className="pointer-events-none absolute inset-x-3 bottom-[8px] z-10">
      {notice !== null && (
        <p
          key={notice.id}
          className="toast-in border-2 border-error bg-base px-2 py-[3px] text-[12px] leading-[1.25] font-semibold text-error shadow-[0_3px_#09090c]"
          title={notice.context ?? undefined}
        >
          {errorText(t, notice.code)}
        </p>
      )}
    </div>
  );
}
