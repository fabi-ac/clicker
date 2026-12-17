import type { Texts } from "../i18n";
import type { TargetView } from "../view";
import { Switch } from "./Switch";

interface Props {
  enabled: boolean;
  selecting: boolean;
  target: TargetView;
  /** Zielwahl nicht möglich, etwa im Blockzustand oder während der Aufnahme. */
  disabled: boolean;
  t: Texts;
  onToggle: (enabled: boolean) => void;
  onSelect: () => void;
}

export function FocusRow({ enabled, selecting, target, disabled, t, onToggle, onSelect }: Props) {
  return (
    <div className="flex flex-col gap-[3px]">
      <div className="flex h-7 items-center gap-2">
        <Switch checked={enabled} label={t.focusCheck} onChange={onToggle} />
        <span className="min-w-0 flex-1 text-[13px] font-semibold">{t.focusCheck}</span>
        <button type="button" className="btn" disabled={disabled && !selecting} onClick={onSelect}>
          {selecting ? t.selectTargetCancel : t.selectTarget}
        </button>
      </div>
      {/* Eine feste Zeile: Zielname, oder der Grund, warum ohne Ziel nicht gestartet wird */}
      <p
        className={`flex h-[15px] gap-1 text-[11px] leading-[15px] ${enabled ? "" : "opacity-50"}`}
        title={target.hasTarget ? target.name : undefined}
      >
        {target.warning !== null ? (
          <span className="truncate text-hint">{target.warning}</span>
        ) : (
          <>
            <span className="flex-none text-light">{t.targetLabel}:</span>
            <span className={`truncate ${target.hasTarget ? "text-text" : "text-light"}`}>{target.name}</span>
          </>
        )}
      </p>
    </div>
  );
}
