import type { Texts } from "./de";

export const en: Texts = {
  appName: "fabi.ac Clicker",

  // Status
  statusReady: "Ready",
  statusActive: "Active",
  statusStopped: "Stopped",
  statusCapturing: "Recording",
  statusPermission: "Permission missing",
  statusHook: "Input blocked",
  statusUnsupported: "Not supported",
  statusSelecting: "Pick target",
  statusSelectingDetail: "Bring a window to the front",
  statusSettingsReset: "Settings were reset",

  // Stop reasons (added to "Stopped")
  stopHotkey: "by hotkey",
  stopFocusLost: "focus lost",
  stopPermissionLost: "permission revoked",
  stopHookFailed: "input hook failed",
  stopPlatformError: "system error while clicking",

  // Block reasons and actions
  blockPermissionHint: "The clicker needs access to input.",
  blockHookHint: "The input hooks have failed.",
  blockUnsupported: "This system is not supported yet.",
  permAccessibility: "Accessibility",
  permInputMonitoring: "Input monitoring",
  recheck: "Check again",
  startFailed: "The clicker could not load its state.",
  retry: "Try again",

  // Error messages
  errorInvalidValue: "This value is not allowed.",
  errorHotkeyNotAllowed: "This key is not allowed as a hotkey.",
  errorPermissionMissing: "The permission is missing.",
  errorNoTarget: "No target window is selected.",
  errorNotSupported: "Not possible on this system.",
  errorPlatformError: "System error. Please try again.",
  errorSettingsUnreadable: "Settings unreadable, defaults active.",

  // CPS
  cpsUnit: "CPS",
  cpsSlider: "Clicks per second",
  cpsMinus: "Slower",
  cpsPlus: "Faster",
  safeMarker: "safe to use on fabi.ac",
  ruleHint: "Autoclickers are explicitly allowed up to {limit} CPS.",

  // Mode and click target
  mode: "Mode",
  modeHold: "Hold",
  modeToggle: "Toggle",
  clickButton: "Click button",
  clickLeft: "Left",
  clickRight: "Right",

  // Hotkey
  hotkey: "Hotkey",
  hotkeyNone: "not set",
  hotkeyRecord: "Record",
  hotkeyCapturing: "Press a key, Esc cancels",
  hotkeyCancel: "Cancel",
  hotkeyClear: "Clear hotkey",

  // Randomizer
  randomizer: "Randomizer",
  randomizerStrength: "Randomizer strength",

  // Focus check
  focusCheck: "Focus check",
  selectTarget: "Pick target",
  selectTargetCancel: "Cancel",
  targetLabel: "Target",
  targetNone: "no target selected",
  targetRequired: "The clicker will not start without a target.",

  // Language and start
  language: "Language",
  langSystem: "System",
  langDe: "DE",
  langEn: "EN",
  start: "Start",
  stop: "Stop",
};
