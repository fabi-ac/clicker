import type { PermissionKind } from "../bridge";
import type { Texts } from "../i18n";
import type { ActionView } from "../view";

interface Props {
  action: ActionView;
  t: Texts;
  onStart: () => void;
  onStop: () => void;
  onRecheck: () => void;
  onOpenSettings: (kind: PermissionKind) => void;
}

export function ActionBar({ action, t, onStart, onStop, onRecheck, onOpenSettings }: Props) {
  if (action.kind === "permission") {
    return (
      <div className="flex flex-col gap-1.5">
        <p className="border-l-[3px] border-error pl-2 text-[12px] leading-[1.25] text-error">{t.blockPermissionHint}</p>
        <div className="flex flex-col gap-1.5">
          {action.missing.length === 0 ? (
            <button type="button" className="btn btn-red w-full" onClick={onRecheck}>
              {t.recheck}
            </button>
          ) : (
            action.missing.map((kind) => (
              <button key={kind} type="button" className="btn btn-red w-full" onClick={() => onOpenSettings(kind)}>
                {kind === "Accessibility" ? t.permAccessibility : t.permInputMonitoring}
              </button>
            ))
          )}
        </div>
      </div>
    );
  }

  if (action.kind === "hook") {
    return (
      <div className="flex flex-col gap-1.5">
        <p className="border-l-[3px] border-error pl-2 text-[12px] leading-[1.25] text-error">
          {action.unsupported ? t.blockUnsupported : t.blockHookHint}
        </p>
        {!action.unsupported && (
          <button type="button" className="btn btn-red w-full" onClick={onRecheck}>
            {t.recheck}
          </button>
        )}
      </div>
    );
  }

  return (
    <button
      type="button"
      className="btn btn-red btn-big"
      disabled={action.disabled}
      onClick={action.running ? onStop : onStart}
    >
      {action.running ? t.stop : t.start}
    </button>
  );
}
