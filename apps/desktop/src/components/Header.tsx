import markUrl from "../assets/mark.png";
import type { StatusView } from "../view";

const TONE_CLASS: Record<StatusView["tone"], string> = {
  ready: "text-text",
  active: "text-active",
  stopped: "text-light",
  warning: "text-hint",
  error: "text-error",
  busy: "text-hint",
};

const DOT_CLASS: Record<StatusView["tone"], string> = {
  ready: "bg-light",
  active: "bg-active",
  stopped: "bg-light",
  warning: "bg-hint",
  error: "bg-error",
  busy: "bg-hint",
};

function Wordmark() {
  return (
    <div className="flex items-center gap-[7px]">
      <img src={markUrl} width={32} height={32} alt="" style={{ imageRendering: "pixelated" }} />
      <span
        className="font-brand text-[18px] leading-none font-normal [font-synthesis:none]"
        aria-label="fabi.ac"
      >
        <span aria-hidden="true">
          <span className="brand-half">f</span>ab<span className="brand-half">i</span>
          <span className="brand-dot">.</span>ac
        </span>
      </span>
    </div>
  );
}

export function Header({ status }: { status: StatusView }) {
  return (
    <header className="flex h-8 items-center justify-between gap-2">
      <Wordmark />
      {/* key startet die Einblendung bei jedem Statuswechsel neu */}
      <div role="status" className="min-w-0 text-right">
        <div key={status.key} className="status-in">
          <div className={`flex items-center justify-end gap-1.5 text-[13px] leading-[1.15] font-bold ${TONE_CLASS[status.tone]}`}>
            <span aria-hidden="true" className={`inline-block h-2 w-2 ${DOT_CLASS[status.tone]}`} />
            {status.label}
          </div>
          {status.detail !== null && (
            <div className="mt-px truncate text-[11px] leading-[1.15] text-light">{status.detail}</div>
          )}
        </div>
      </div>
    </header>
  );
}
