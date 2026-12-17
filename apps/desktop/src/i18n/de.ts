export const de = {
  appName: "fabi.ac Clicker",

  // Status
  statusReady: "Bereit",
  statusActive: "Aktiv",
  statusStopped: "Gestoppt",
  statusCapturing: "Aufnahme läuft",
  statusPermission: "Berechtigung fehlt",
  statusHook: "Eingabe blockiert",
  statusUnsupported: "Nicht unterstützt",
  statusSelecting: "Ziel wählen",
  statusSelectingDetail: "Fenster in den Vordergrund holen",
  statusSettingsReset: "Einstellungen zurückgesetzt",

  // Stoppgründe (Zusatz zu "Gestoppt")
  stopHotkey: "per Hotkey",
  stopFocusLost: "Fokus verloren",
  stopPermissionLost: "Berechtigung entzogen",
  stopHookFailed: "Eingabe-Hook ausgefallen",
  stopPlatformError: "Systemfehler beim Klicken",

  // Blockgründe und Aktionen
  blockPermissionHint: "Der Clicker braucht Zugriff auf Eingaben.",
  blockHookHint: "Die Eingabe-Hooks sind ausgefallen.",
  blockUnsupported: "Dieses System wird noch nicht unterstützt.",
  permAccessibility: "Bedienungshilfen",
  permInputMonitoring: "Eingabeüberwachung",
  recheck: "Erneut prüfen",
  startFailed: "Der Clicker konnte seinen Zustand nicht laden.",
  retry: "Erneut versuchen",

  // Fehlermeldungen
  errorInvalidValue: "Dieser Wert ist nicht zulässig.",
  errorHotkeyNotAllowed: "Diese Taste ist als Hotkey nicht erlaubt.",
  errorPermissionMissing: "Die Berechtigung fehlt.",
  errorNoTarget: "Es ist kein Zielfenster gewählt.",
  errorNotSupported: "Das geht auf diesem System nicht.",
  errorPlatformError: "Systemfehler. Bitte erneut versuchen.",
  errorSettingsUnreadable: "Einstellungen unlesbar, Standardwerte aktiv.",

  // CPS
  cpsUnit: "CPS",
  cpsSlider: "Klicks pro Sekunde",
  cpsMinus: "Langsamer",
  cpsPlus: "Schneller",
  safeMarker: "safe to use auf fabi.ac",
  ruleHint: "Autoclicker sind bis {limit} CPS ausdrücklich erlaubt.",

  // Modus und Klickziel
  mode: "Modus",
  modeHold: "Halten",
  modeToggle: "Umschalten",
  clickButton: "Klickziel",
  clickLeft: "Links",
  clickRight: "Rechts",

  // Hotkey
  hotkey: "Hotkey",
  hotkeyNone: "nicht gesetzt",
  hotkeyRecord: "Aufnehmen",
  hotkeyCapturing: "Taste drücken, Esc bricht ab",
  hotkeyCancel: "Abbrechen",
  hotkeyClear: "Hotkey entfernen",

  // Randomizer
  randomizer: "Randomizer",
  randomizerStrength: "Stärke des Randomizers",

  // Fokus-Check
  focusCheck: "Fokus-Check",
  selectTarget: "Ziel wählen",
  selectTargetCancel: "Abbrechen",
  targetLabel: "Ziel",
  targetNone: "kein Ziel gewählt",
  targetRequired: "Ohne Ziel startet der Clicker nicht.",

  // Sprache und Start
  language: "Sprache",
  langSystem: "System",
  langDe: "DE",
  langEn: "EN",
  start: "Start",
  stop: "Stop",
} as const;

export type Texts = { readonly [K in keyof typeof de]: string };
