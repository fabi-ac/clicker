import type { Limits } from "../bridge";
import type { Texts } from "../i18n";
import type { Language } from "../language";
import { formatCps, markerPercent, ruleHintText, sliderPercent, snapCps, stepCps } from "../view";
import type { CSSProperties } from "react";

interface Props {
  cps: number;
  limits: Limits;
  t: Texts;
  language: Language;
  showRuleHint: boolean;
  onChange: (cps: number) => void;
}

const THUMB = 14;
/** Halbe Breite der Marken-Beschriftung, damit sie nicht über den Rand ragt. */
const LABEL_HALF = 72;

export function CpsControl({ cps, limits, t, language, showRuleHint, onChange }: Props) {
  const over = showRuleHint;
  const marker = markerPercent(limits);
  const along = (percent: number) => `calc(${THUMB / 2}px + (100% - ${THUMB}px) * ${percent / 100})`;
  const sliderStyle = {
    "--p": sliderPercent(cps, limits) / 100,
    "--fill-color": over ? "var(--color-hint)" : "var(--color-red-button)",
  } as CSSProperties;

  return (
    <section className="flex flex-col gap-0.5">
      <div className="flex items-baseline gap-2 leading-none">
        <output className="font-mono text-[36px] leading-none font-bold tabular-nums" aria-live="off">
          {formatCps(cps, limits, language)}
        </output>
        <span className="font-pixel text-[11px] font-bold text-light uppercase">{t.cpsUnit}</span>
      </div>

      <div className="flex items-center gap-2">
        <button
          type="button"
          className="btn btn-square"
          aria-label={t.cpsMinus}
          disabled={cps <= limits.cps_min}
          onClick={() => onChange(stepCps(cps, -1, limits))}
        >
          -
        </button>
        <div className="relative min-w-0 flex-1">
          <input
            type="range"
            className="slider"
            aria-label={t.cpsSlider}
            min={limits.cps_min}
            max={limits.cps_max}
            step={limits.cps_step}
            value={cps}
            style={sliderStyle}
            onChange={(event) => onChange(snapCps(event.currentTarget.valueAsNumber, limits))}
          />
          <span
            aria-hidden="true"
            className="pointer-events-none absolute top-[3px] h-[18px] w-0.5 -translate-x-1/2 bg-hint"
            style={{ left: along(marker) }}
          />
          <div className="relative h-[15px]">
            <span
              className="absolute top-0 -translate-x-1/2 text-[11px] leading-[15px] whitespace-nowrap text-hint"
              style={{ left: `clamp(${LABEL_HALF}px, ${along(marker)}, calc(100% - ${LABEL_HALF}px))` }}
            >
              {t.safeMarker}
            </span>
          </div>
        </div>
        <button
          type="button"
          className="btn btn-square"
          aria-label={t.cpsPlus}
          disabled={cps >= limits.cps_max}
          onClick={() => onChange(stepCps(cps, 1, limits))}
        >
          +
        </button>
      </div>

      {/* Platz bleibt reserviert, damit nichts springt, wenn der Hinweis erscheint */}
      <div className="h-[18px]">
        {over && (
          <p className="toast-in border-l-[3px] border-hint pl-2 text-[11px] leading-[18px] text-hint">
            {ruleHintText(t, limits, language)}
          </p>
        )}
      </div>
    </section>
  );
}
