import type { Limits } from "../bridge";
import type { Texts } from "../i18n";
import { Switch } from "./Switch";
import { strengthPercent } from "../view";
import type { CSSProperties } from "react";

interface Props {
  enabled: boolean;
  strength: number;
  limits: Limits;
  t: Texts;
  onToggle: (enabled: boolean) => void;
  onStrength: (percent: number) => void;
}

export function RandomizerRow({ enabled, strength, limits, t, onToggle, onStrength }: Props) {
  const max = Math.round(limits.randomizer_max * 100);
  const percent = strengthPercent(strength, limits);
  const style = { "--p": max === 0 ? 0 : percent / max } as CSSProperties;
  return (
    <div className="flex h-7 items-center gap-2">
      <Switch checked={enabled} label={t.randomizer} onChange={onToggle} />
      <span className="w-[78px] flex-none text-[13px] font-semibold">{t.randomizer}</span>
      <input
        type="range"
        className="slider min-w-0 flex-1"
        aria-label={t.randomizerStrength}
        min={0}
        max={max}
        step={1}
        value={percent}
        disabled={!enabled}
        style={style}
        onChange={(event) => onStrength(event.currentTarget.valueAsNumber)}
      />
      <span className="w-[34px] flex-none text-right font-mono text-[12px] font-semibold tabular-nums">{percent} %</span>
    </div>
  );
}
