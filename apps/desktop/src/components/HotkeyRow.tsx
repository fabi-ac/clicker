import type { Hotkey } from "../bridge";
import type { Texts } from "../i18n";

interface Props {
  hotkey: Hotkey | null;
  capturing: boolean;
  /** Während der Zielwahl oder im Blockzustand nicht aufnehmen. */
  disabled: boolean;
  t: Texts;
  onRecord: () => void;
  onCancel: () => void;
  onClear: () => void;
}

export function HotkeyRow({ hotkey, capturing, disabled, t, onRecord, onCancel, onClear }: Props) {
  return (
    <div className="flex h-[30px] items-center gap-2">
      {capturing ? (
        <>
          <span className="min-w-0 flex-1 border-2 border-focus px-2 py-[3px] text-[12px] leading-[1.2] font-semibold text-text">
            {t.hotkeyCapturing}
          </span>
          <button type="button" className="btn" onClick={onCancel}>
            {t.hotkeyCancel}
          </button>
        </>
      ) : (
        <>
          <span className="caption w-[52px] flex-none">{t.hotkey}</span>
          <span
            className={`min-w-0 flex-1 truncate border-2 border-line bg-panel px-2 py-[3px] font-mono text-[13px] leading-[1.2] font-semibold ${hotkey ? "text-text" : "text-light"}`}
            title={hotkey?.label}
          >
            {hotkey ? hotkey.label : t.hotkeyNone}
          </span>
          {hotkey && (
            <button
              type="button"
              className="btn btn-square"
              aria-label={t.hotkeyClear}
              title={t.hotkeyClear}
              disabled={disabled}
              onClick={onClear}
            >
              x
            </button>
          )}
          <button type="button" className="btn" disabled={disabled} onClick={onRecord}>
            {t.hotkeyRecord}
          </button>
        </>
      )}
    </div>
  );
}
