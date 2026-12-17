// Mock-Bridge für die Browser-Vorschau (kein Tauri). Zustand per URL:
// ?mock=idle|running|blocked-permission|blocked-hook|capturing|over-limit|stopped-focus|selecting|settings-error
// dazu &lang=de|en, optional &cps=<zahl> und &platform=windows|macos|other.

import {
  IpcFailure,
  type AppState,
  type Backend,
  type CaptureResult,
  type ConfigPatch,
  type ErrorCode,
  type Handlers,
  type Platform,
} from "./bridge";
import type { LanguageSetting } from "./language";

export const MOCK_NAMES = [
  "idle",
  "running",
  "blocked-permission",
  "blocked-hook",
  "capturing",
  "over-limit",
  "stopped-focus",
  "selecting",
  "settings-error",
] as const;
export type MockName = (typeof MOCK_NAMES)[number];

export function isMockName(value: string | null): value is MockName {
  return (MOCK_NAMES as readonly string[]).includes(value ?? "");
}

const LIMITS: AppState["limits"] = {
  cps_max: 22,
  cps_min: 1,
  cps_step: 0.1,
  hold_ms_max: 100,
  hold_ms_min: 1,
  randomizer_max: 0.25,
  rule_cps_limit: 14,
};

function baseState(): AppState {
  return {
    block: null,
    config: {
      click_button: "Left",
      cps: 14,
      focus_check_enabled: false,
      hold_ms: 25,
      hotkey: { label: "F", trigger: { Key: 70 } },
      language: "System",
      mode: "Hold",
      randomizer_enabled: false,
      randomizer_strength: 0.1,
    },
    last_stop: null,
    limits: LIMITS,
    over_rule_limit: false,
    permissions: { accessibility: true, input_monitoring: true },
    phase: "Idle",
    platform: "windows",
    revision: 0,
    selecting_target: false,
    settings_error: false,
    target_name: null,
  };
}

export interface MockOptions {
  language?: LanguageSetting;
  cps?: number;
  platform?: Platform;
}

/** Ausgangszustand je Vorschau-Name. Reine Funktion, damit sie testbar bleibt. */
export function mockState(name: MockName, options: MockOptions = {}): AppState {
  const state = baseState();
  switch (name) {
    case "idle":
      break;
    case "running":
      state.phase = "Running";
      state.config.randomizer_enabled = true;
      break;
    case "blocked-permission":
      state.phase = "Blocked";
      state.block = "Permission";
      state.platform = "macos";
      state.permissions = { accessibility: false, input_monitoring: false };
      break;
    case "blocked-hook":
      state.phase = "Blocked";
      state.block = "Hook";
      break;
    case "capturing":
      state.phase = "Capturing";
      break;
    case "over-limit":
      state.config.cps = 18.5;
      state.over_rule_limit = true;
      break;
    case "stopped-focus":
      state.last_stop = "FocusLost";
      state.config.focus_check_enabled = true;
      state.target_name = "Minecraft 1.8.9 - Multiplayer (3rd-party Server)";
      break;
    case "selecting":
      state.config.focus_check_enabled = true;
      state.selecting_target = true;
      break;
    case "settings-error":
      state.settings_error = true;
      break;
  }
  if (options.language) state.config.language = options.language;
  if (options.platform) state.platform = options.platform;
  if (options.cps !== undefined) state.config.cps = options.cps;
  state.over_rule_limit = state.config.cps > state.limits.rule_cps_limit;
  return state;
}

export function parseMockQuery(search: string): { name: MockName; options: MockOptions } {
  const params = new URLSearchParams(search);
  const mock = params.get("mock");
  const lang = params.get("lang");
  const platform = params.get("platform");
  const cps = Number(params.get("cps"));
  const options: MockOptions = {};
  if (lang === "de") options.language = "De";
  if (lang === "en") options.language = "En";
  if (platform === "windows" || platform === "macos" || platform === "other") options.platform = platform;
  if (params.get("cps") !== null && Number.isFinite(cps)) options.cps = cps;
  return { name: isMockName(mock) ? mock : "idle", options };
}

function fail(code: ErrorCode): never {
  throw new IpcFailure({ code, context: null });
}

function roundTo(value: number, step: number): number {
  return Number((Math.round(value / step) * step).toFixed(3));
}

class MockBackend implements Backend {
  private state: AppState;
  private readonly listeners = new Set<Handlers>();
  private targetTimer: number | undefined;
  private keyListener: ((event: KeyboardEvent) => void) | null = null;

  constructor(initial: AppState) {
    this.state = initial;
    if (initial.phase === "Capturing") this.listenForKey();
  }

  private set(next: AppState): AppState {
    this.state = {
      ...next,
      over_rule_limit: next.config.cps > next.limits.rule_cps_limit,
      revision: this.state.revision + 1,
    };
    for (const handlers of this.listeners) handlers.onState(this.state);
    return this.state;
  }

  private emitCapture(result: CaptureResult) {
    for (const handlers of this.listeners) handlers.onCapture(result);
  }

  private listenForKey() {
    this.stopListening();
    this.keyListener = (event) => {
      if (event.key === "Escape") {
        this.finishCapture("Cancelled");
      } else if (event.key === "Tab") {
        return;
      } else {
        const label = event.key.length === 1 ? event.key.toUpperCase() : event.key;
        this.finishCapture({ Captured: { label, trigger: { Key: event.keyCode } } });
      }
      event.preventDefault();
    };
    window.addEventListener("keydown", this.keyListener);
  }

  private stopListening() {
    if (this.keyListener) window.removeEventListener("keydown", this.keyListener);
    this.keyListener = null;
  }

  private finishCapture(result: CaptureResult) {
    this.stopListening();
    if (typeof result === "object" && "Captured" in result) {
      this.set({ ...this.state, phase: "Idle", config: { ...this.state.config, hotkey: result.Captured } });
    } else {
      this.set({ ...this.state, phase: "Idle" });
    }
    this.emitCapture(result);
  }

  async getState() {
    return this.state;
  }

  async updateConfig(patch: ConfigPatch) {
    const { limits } = this.state;
    const config = { ...this.state.config };
    if (patch.cps !== undefined) {
      const cps = roundTo(patch.cps, limits.cps_step);
      if (!Number.isFinite(cps) || cps < limits.cps_min || cps > limits.cps_max) fail("InvalidValue");
      config.cps = cps;
    }
    if (patch.randomizer_strength !== undefined) {
      const strength = patch.randomizer_strength;
      if (!Number.isFinite(strength) || strength < 0 || strength > limits.randomizer_max) fail("InvalidValue");
      config.randomizer_strength = strength;
    }
    if (patch.hold_ms !== undefined) {
      if (patch.hold_ms < limits.hold_ms_min || patch.hold_ms > limits.hold_ms_max) fail("InvalidValue");
      config.hold_ms = patch.hold_ms;
    }
    if (patch.mode !== undefined) config.mode = patch.mode;
    if (patch.click_button !== undefined) config.click_button = patch.click_button;
    if (patch.randomizer_enabled !== undefined) config.randomizer_enabled = patch.randomizer_enabled;
    if (patch.focus_check_enabled !== undefined) config.focus_check_enabled = patch.focus_check_enabled;
    if (patch.language !== undefined) config.language = patch.language;
    if (patch.clear_hotkey) config.hotkey = null;
    return this.set({ ...this.state, config });
  }

  async startCapture() {
    if (this.state.phase === "Blocked") fail("PermissionMissing");
    this.listenForKey();
    return this.set({ ...this.state, phase: "Capturing" });
  }

  async cancelCapture() {
    this.stopListening();
    const phase = this.state.phase === "Capturing" ? "Idle" : this.state.phase;
    return this.set({ ...this.state, phase });
  }

  async start() {
    const { phase, config, target_name } = this.state;
    if (phase === "Running") return this.state;
    if (phase === "Blocked") fail("PermissionMissing");
    if (phase === "Capturing") return this.state;
    if (config.focus_check_enabled && target_name === null) fail("NoTarget");
    return this.set({ ...this.state, phase: "Running", last_stop: null });
  }

  async stop() {
    if (this.state.phase !== "Running") return this.state;
    return this.set({ ...this.state, phase: "Idle", last_stop: "User" });
  }

  async selectTarget() {
    window.clearTimeout(this.targetTimer);
    if (this.state.selecting_target) {
      return this.set({ ...this.state, selecting_target: false });
    }
    this.targetTimer = window.setTimeout(() => {
      this.set({ ...this.state, selecting_target: false, target_name: "Minecraft 1.8.9" });
    }, 1800);
    return this.set({ ...this.state, selecting_target: true });
  }

  async checkPermissions() {
    const { block, platform } = this.state;
    if (block === "Permission") {
      return this.set({
        ...this.state,
        phase: "Idle",
        block: null,
        permissions: { accessibility: true, input_monitoring: true },
      });
    }
    if (block === "Hook" && platform === "windows") {
      return this.set({ ...this.state, phase: "Idle", block: null });
    }
    return this.state;
  }

  async openPermissionSettings() {
    // Im Browser gibt es keine Systemeinstellungen.
  }

  async subscribe(handlers: Handlers) {
    this.listeners.add(handlers);
    return () => {
      this.listeners.delete(handlers);
    };
  }
}

export function createMockBackend(search: string): Backend {
  const { name, options } = parseMockQuery(search);
  return new MockBackend(mockState(name, options));
}
