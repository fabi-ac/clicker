import type { Texts } from "../i18n";

/** Ersatz für die Oberfläche, wenn Rust beim Start keinen Zustand liefert. */
export function StartupError({ t, onRetry }: { t: Texts; onRetry: () => void }) {
  return (
    <main className="flex h-screen flex-col items-stretch justify-center gap-3 bg-base px-4">
      <p role="alert" className="border-l-2 border-error pl-2 text-[13px] leading-[1.3] font-semibold text-error">
        {t.startFailed}
      </p>
      <button type="button" className="btn btn-red btn-big" onClick={onRetry}>
        {t.retry}
      </button>
    </main>
  );
}
