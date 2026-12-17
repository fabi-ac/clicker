import { useEffect } from "react";
import { ActionBar } from "./components/ActionBar";
import { CpsControl } from "./components/CpsControl";
import { FocusRow } from "./components/FocusRow";
import { Header } from "./components/Header";
import { HotkeyRow } from "./components/HotkeyRow";
import { LanguageRow } from "./components/LanguageRow";
import { RandomizerRow } from "./components/RandomizerRow";
import { Segmented } from "./components/Segmented";
import { StartupError } from "./components/StartupError";
import { Toast } from "./components/Toast";
import { texts } from "./i18n";
import { pickLanguage } from "./language";
import { useClicker } from "./useClicker";
import { actionView, hints, statusView, strengthFromPercent, targetView } from "./view";

export function App() {
  const clicker = useClicker();
  const { state, drafts } = clicker;
  const language = pickLanguage(state?.config.language ?? "System", navigator.language);
  const t = texts(language);

  useEffect(() => {
    document.documentElement.lang = language === "De" ? "de" : "en";
    document.title = t.appName;
  }, [language, t.appName]);

  if (state === null) {
    return clicker.failed ? <StartupError t={t} onRetry={clicker.retry} /> : <main className="h-screen bg-base" />;
  }

  const { config, limits } = state;
  const cps = drafts.cps ?? config.cps;
  const strength = drafts.randomizer_strength ?? config.randomizer_strength;
  const shown = hints(state, cps);
  const blocked = state.phase === "Blocked";

  return (
    <main className="relative flex h-screen flex-col gap-1 overflow-hidden px-3 pt-1.5 pb-2.5">
      <Header status={statusView(state, t)} />

      <CpsControl
        cps={cps}
        limits={limits}
        t={t}
        language={language}
        showRuleHint={shown.ruleHint}
        onChange={(value) => clicker.setDraft("cps", value)}
      />

      <div className="grid grid-cols-2 gap-3">
        <div className="flex flex-col gap-[3px]">
          <span className="caption">{t.mode}</span>
          <Segmented
            name="mode"
            label={t.mode}
            value={config.mode}
            onChange={(mode) => clicker.patch({ mode })}
            options={[
              { value: "Hold", label: t.modeHold },
              { value: "Toggle", label: t.modeToggle },
            ]}
          />
        </div>
        <div className="flex flex-col gap-[3px]">
          <span className="caption">{t.clickButton}</span>
          <Segmented
            name="click"
            label={t.clickButton}
            value={config.click_button}
            onChange={(click_button) => clicker.patch({ click_button })}
            options={[
              { value: "Left", label: t.clickLeft },
              { value: "Right", label: t.clickRight },
            ]}
          />
        </div>
      </div>

      <HotkeyRow
        hotkey={config.hotkey}
        capturing={shown.capturing}
        disabled={blocked || state.selecting_target}
        t={t}
        onRecord={clicker.startCapture}
        onCancel={clicker.cancelCapture}
        onClear={() => clicker.patch({ clear_hotkey: true })}
      />

      <RandomizerRow
        enabled={config.randomizer_enabled}
        strength={strength}
        limits={limits}
        t={t}
        onToggle={(randomizer_enabled) => clicker.patch({ randomizer_enabled })}
        onStrength={(percent) => clicker.setDraft("randomizer_strength", strengthFromPercent(percent, limits))}
      />

      <FocusRow
        enabled={config.focus_check_enabled}
        selecting={state.selecting_target}
        target={targetView(state, t)}
        disabled={blocked || shown.capturing}
        t={t}
        onToggle={(focus_check_enabled) => clicker.patch({ focus_check_enabled })}
        onSelect={clicker.selectTarget}
      />

      <div className="mt-auto flex flex-col gap-1">
        <LanguageRow value={config.language} t={t} onChange={(value) => clicker.patch({ language: value })} />
        <ActionBar
          action={actionView(state)}
          t={t}
          onStart={clicker.start}
          onStop={clicker.stop}
          onRecheck={clicker.checkPermissions}
          onOpenSettings={clicker.openPermissionSettings}
        />
      </div>

      <Toast notice={clicker.notice} t={t} />
    </main>
  );
}
