// Typisierte Brücke zu Rust. Die Typen sind von Hand gepflegt und werden in
// bridge.test.ts gegen bridge.sample.json geprüft, das der Rust-Test schreibt.

import type { LanguageSetting } from "./language";

export type Phase = "Idle" | "Capturing" | "Running" | "Blocked";
export type BlockReason = "Permission" | "Hook";
export type StopReason = "User" | "Hotkey" | "FocusLost" | "PermissionLost" | "HookFailed" | "PlatformError";
export type ErrorCode =
  | "InvalidValue"
  | "HotkeyNotAllowed"
  | "PermissionMissing"
  | "NoTarget"
  | "NotSupported"
  | "PlatformError"
  | "SettingsUnreadable";
export type Platform = "windows" | "macos" | "other";
export type Mode = "Hold" | "Toggle";
export type ClickButton = "Left" | "Right";
export type MouseButton = "Left" | "Right" | "Middle" | "X1" | "X2";
export type PermissionKind = "Accessibility" | "InputMonitoring";
export type Trigger = { Key: number } | { Mouse: MouseButton };

export interface Hotkey {
  label: string;
  trigger: Trigger;
}

export interface Config {
  click_button: ClickButton;
  cps: number;
  focus_check_enabled: boolean;
  hold_ms: number;
  hotkey: Hotkey | null;
  language: LanguageSetting;
  mode: Mode;
  randomizer_enabled: boolean;
  randomizer_strength: number;
}

export interface Limits {
  cps_max: number;
  cps_min: number;
  cps_step: number;
  hold_ms_max: number;
  hold_ms_min: number;
  randomizer_max: number;
  rule_cps_limit: number;
}

export interface Permissions {
  accessibility: boolean;
  input_monitoring: boolean;
}

export interface AppState {
  block: BlockReason | null;
  config: Config;
  last_stop: StopReason | null;
  limits: Limits;
  over_rule_limit: boolean;
  permissions: Permissions;
  phase: Phase;
  platform: Platform;
  selecting_target: boolean;
  settings_error: boolean;
  /** Steigt mit jeder sichtbaren Änderung in Rust. Ältere Stände werden verworfen. */
  revision: number;
  target_name: string | null;
}

export type CaptureResult = "Cancelled" | { Captured: Hotkey } | { Rejected: ErrorCode };

export interface IpcError {
  code: ErrorCode;
  context: string | null;
}

/** Teil-Update für `update_config`. Unbekannte Felder lehnt Rust ab. */
export interface ConfigPatch {
  cps?: number;
  mode?: Mode;
  click_button?: ClickButton;
  hold_ms?: number;
  randomizer_enabled?: boolean;
  randomizer_strength?: number;
  clear_hotkey?: boolean;
  focus_check_enabled?: boolean;
  language?: LanguageSetting;
}

// ---- Laufzeit-Guards: exakte Schlüsselmenge, damit Abweichungen auffallen ----

type Rec = Record<string, unknown>;

function isRec(value: unknown): value is Rec {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function hasExactKeys(value: Rec, keys: readonly string[]): boolean {
  const actual = Object.keys(value);
  return actual.length === keys.length && keys.every((key) => key in value);
}

function oneOf<T extends string>(value: unknown, allowed: readonly T[]): value is T {
  return typeof value === "string" && (allowed as readonly string[]).includes(value);
}

const num = (value: unknown): value is number => typeof value === "number" && Number.isFinite(value);
const bool = (value: unknown): value is boolean => typeof value === "boolean";
const nullOr = <T>(value: unknown, check: (v: unknown) => v is T): boolean => value === null || check(value);
const str = (value: unknown): value is string => typeof value === "string";

export const PHASES = ["Idle", "Capturing", "Running", "Blocked"] as const;
export const BLOCKS = ["Permission", "Hook"] as const;
export const STOP_REASONS = ["User", "Hotkey", "FocusLost", "PermissionLost", "HookFailed", "PlatformError"] as const;
export const ERROR_CODES = [
  "InvalidValue",
  "HotkeyNotAllowed",
  "PermissionMissing",
  "NoTarget",
  "NotSupported",
  "PlatformError",
  "SettingsUnreadable",
] as const;
const PLATFORMS = ["windows", "macos", "other"] as const;
const MODES = ["Hold", "Toggle"] as const;
const CLICK_BUTTONS = ["Left", "Right"] as const;
const MOUSE_BUTTONS = ["Left", "Right", "Middle", "X1", "X2"] as const;
const LANGUAGES = ["System", "De", "En"] as const;

export function isErrorCode(value: unknown): value is ErrorCode {
  return oneOf(value, ERROR_CODES);
}

function isTrigger(value: unknown): value is Trigger {
  if (!isRec(value)) return false;
  if (hasExactKeys(value, ["Key"])) return num(value["Key"]);
  if (hasExactKeys(value, ["Mouse"])) return oneOf(value["Mouse"], MOUSE_BUTTONS);
  return false;
}

export function isHotkey(value: unknown): value is Hotkey {
  return isRec(value) && hasExactKeys(value, ["label", "trigger"]) && str(value["label"]) && isTrigger(value["trigger"]);
}

function isConfig(value: unknown): value is Config {
  return (
    isRec(value) &&
    hasExactKeys(value, [
      "click_button",
      "cps",
      "focus_check_enabled",
      "hold_ms",
      "hotkey",
      "language",
      "mode",
      "randomizer_enabled",
      "randomizer_strength",
    ]) &&
    oneOf(value["click_button"], CLICK_BUTTONS) &&
    num(value["cps"]) &&
    bool(value["focus_check_enabled"]) &&
    num(value["hold_ms"]) &&
    nullOr(value["hotkey"], isHotkey) &&
    oneOf(value["language"], LANGUAGES) &&
    oneOf(value["mode"], MODES) &&
    bool(value["randomizer_enabled"]) &&
    num(value["randomizer_strength"])
  );
}

function isLimits(value: unknown): value is Limits {
  return (
    isRec(value) &&
    hasExactKeys(value, [
      "cps_max",
      "cps_min",
      "cps_step",
      "hold_ms_max",
      "hold_ms_min",
      "randomizer_max",
      "rule_cps_limit",
    ]) &&
    Object.values(value).every(num)
  );
}

function isPermissions(value: unknown): value is Permissions {
  return (
    isRec(value) &&
    hasExactKeys(value, ["accessibility", "input_monitoring"]) &&
    bool(value["accessibility"]) &&
    bool(value["input_monitoring"])
  );
}

export function isAppState(value: unknown): value is AppState {
  return (
    isRec(value) &&
    hasExactKeys(value, [
      "block",
      "config",
      "last_stop",
      "limits",
      "over_rule_limit",
      "permissions",
      "phase",
      "platform",
      "revision",
      "selecting_target",
      "settings_error",
      "target_name",
    ]) &&
    (value["block"] === null || oneOf(value["block"], BLOCKS)) &&
    isConfig(value["config"]) &&
    (value["last_stop"] === null || oneOf(value["last_stop"], STOP_REASONS)) &&
    isLimits(value["limits"]) &&
    bool(value["over_rule_limit"]) &&
    isPermissions(value["permissions"]) &&
    oneOf(value["phase"], PHASES) &&
    oneOf(value["platform"], PLATFORMS) &&
    num(value["revision"]) &&
    bool(value["selecting_target"]) &&
    bool(value["settings_error"]) &&
    nullOr(value["target_name"], str)
  );
}

export function isCaptureResult(value: unknown): value is CaptureResult {
  if (value === "Cancelled") return true;
  if (!isRec(value)) return false;
  if (hasExactKeys(value, ["Captured"])) return isHotkey(value["Captured"]);
  if (hasExactKeys(value, ["Rejected"])) return isErrorCode(value["Rejected"]);
  return false;
}

export function isIpcError(value: unknown): value is IpcError {
  return isRec(value) && hasExactKeys(value, ["code", "context"]) && isErrorCode(value["code"]) && nullOr(value["context"], str);
}

/** Fehler eines Kommandos. Trägt den Code, aus dem die UI den Text wählt. */
export class IpcFailure extends Error {
  readonly code: ErrorCode;
  readonly context: string | null;

  constructor(error: IpcError) {
    super(error.context ?? error.code);
    this.name = "IpcFailure";
    this.code = error.code;
    this.context = error.context;
  }
}

export function toIpcError(raw: unknown): IpcError {
  if (raw instanceof IpcFailure) return { code: raw.code, context: raw.context };
  if (isIpcError(raw)) return raw;
  return { code: "PlatformError", context: raw instanceof Error ? raw.message : null };
}

// ---- Backend: Tauri oder Mock für die Browser-Vorschau ----

export interface Handlers {
  onState: (state: AppState) => void;
  onCapture: (result: CaptureResult) => void;
  onError: (error: IpcError) => void;
}

export type Unsubscribe = () => void;

export interface Backend {
  getState(): Promise<AppState>;
  updateConfig(patch: ConfigPatch): Promise<AppState>;
  startCapture(): Promise<AppState>;
  cancelCapture(): Promise<AppState>;
  start(): Promise<AppState>;
  stop(): Promise<AppState>;
  selectTarget(): Promise<AppState>;
  checkPermissions(): Promise<AppState>;
  openPermissionSettings(kind: PermissionKind): Promise<void>;
  subscribe(handlers: Handlers): Promise<Unsubscribe>;
}

export function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

async function invokeRaw(command: string, args?: Record<string, unknown>): Promise<unknown> {
  const { invoke } = await import("@tauri-apps/api/core");
  try {
    return await invoke<unknown>(command, args);
  } catch (raw) {
    throw new IpcFailure(toIpcError(raw));
  }
}

async function invokeState(command: string, args?: Record<string, unknown>): Promise<AppState> {
  const raw = await invokeRaw(command, args);
  if (!isAppState(raw)) {
    throw new IpcFailure({ code: "PlatformError", context: "Unerwartete Antwort von Rust" });
  }
  return raw;
}

const tauriBackend: Backend = {
  getState: () => invokeState("get_state"),
  updateConfig: (patch) => invokeState("update_config", { patch }),
  startCapture: () => invokeState("start_capture"),
  cancelCapture: () => invokeState("cancel_capture"),
  start: () => invokeState("start"),
  stop: () => invokeState("stop"),
  selectTarget: () => invokeState("select_target"),
  checkPermissions: () => invokeState("check_permissions"),
  openPermissionSettings: async (kind) => {
    await invokeRaw("open_permission_settings", { kind });
  },
  async subscribe(handlers) {
    const { listen } = await import("@tauri-apps/api/event");
    const stops = await Promise.all([
      listen<unknown>("state", (event) => {
        if (isAppState(event.payload)) handlers.onState(event.payload);
      }),
      listen<unknown>("capture", (event) => {
        if (isCaptureResult(event.payload)) handlers.onCapture(event.payload);
      }),
      listen<unknown>("error", (event) => {
        if (isIpcError(event.payload)) handlers.onError(event.payload);
      }),
    ]);
    return () => {
      for (const stop of stops) stop();
    };
  },
};

let backendPromise: Promise<Backend> | null = null;

function backend(): Promise<Backend> {
  backendPromise ??= isTauri()
    ? Promise.resolve(tauriBackend)
    : import("./mock").then((mock) => mock.createMockBackend(window.location.search));
  return backendPromise;
}

export const getState = async () => (await backend()).getState();
export const updateConfig = async (patch: ConfigPatch) => (await backend()).updateConfig(patch);
export const startCapture = async () => (await backend()).startCapture();
export const cancelCapture = async () => (await backend()).cancelCapture();
export const start = async () => (await backend()).start();
export const stop = async () => (await backend()).stop();
export const selectTarget = async () => (await backend()).selectTarget();
export const checkPermissions = async () => (await backend()).checkPermissions();
export const openPermissionSettings = async (kind: PermissionKind) => (await backend()).openPermissionSettings(kind);
export const subscribe = async (handlers: Handlers) => (await backend()).subscribe(handlers);
