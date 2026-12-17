export type Lang = "de" | "en";

export interface Texts {
  htmlTitle: string;
  downloadsTitle: string;
  loading: string;
  version: string;
  downloadWindows: string;
  downloadMacos: string;
  matchesSystem: string;
  desktopOnly: string;
  fileMissing: string;
  noAsset: string;
  rateLimit: string;
  noRelease: string;
  error: string;
  releasePage: string;
  externalLink: string;
  testerTitle: string;
  padIdle: string;
  padRunning: string;
  padDone: string;
  padLabel: string;
  cpsLabel: string;
  timeLeft: string;
  resultText: string;
  testHint: string;
  reset: string;
}

export const de: Texts = {
  htmlTitle: "fabi.ac Clicker: Download und CPS-Test",
  downloadsTitle: "Download",
  loading: "Lade die aktuelle Version …",
  version: "Aktuelle Version: {tag}",
  downloadWindows: "Windows (.exe)",
  downloadMacos: "macOS (.dmg)",
  matchesSystem: "Passt zu deinem System",
  desktopOnly: "Der Clicker ist ein Desktop-Programm für Windows und macOS.",
  fileMissing: "Diese Datei fehlt im Release.",
  noAsset: "Das aktuelle Release enthält noch keine Downloads.",
  rateLimit: "GitHub hat Anfragen aus diesem Netzwerk vorübergehend begrenzt. Bitte versuche es später noch einmal.",
  noRelease: "Es gibt noch kein Release.",
  error: "Die aktuelle Version konnte nicht geladen werden.",
  releasePage: "Zur Release-Seite",
  externalLink: "öffnet in einem neuen Tab",
  testerTitle: "CPS-Test",
  padIdle: "Hier klicken, um zu starten",
  padRunning: "Weiterklicken",
  padDone: "Test beendet",
  padLabel: "Klickfläche für den CPS-Test, nur Mausklicks zählen",
  cpsLabel: "Klicks pro Sekunde",
  timeLeft: "Noch {s} s",
  resultText: "Ergebnis: {cps} CPS ({n} Klicks in 5 Sekunden)",
  testHint: "Der Test startet mit dem ersten Klick und dauert 5 Sekunden. Nur Klicks mit der linken Maustaste zählen, die Tastatur nicht.",
  reset: "Zurücksetzen",
};

export const en: Texts = {
  htmlTitle: "fabi.ac Clicker: download and CPS test",
  downloadsTitle: "Download",
  loading: "Loading the latest version …",
  version: "Latest version: {tag}",
  downloadWindows: "Windows (.exe)",
  downloadMacos: "macOS (.dmg)",
  matchesSystem: "Matches your system",
  desktopOnly: "The clicker is a desktop program for Windows and macOS.",
  fileMissing: "This file is missing from the release.",
  noAsset: "The latest release does not contain any downloads yet.",
  rateLimit: "GitHub has temporarily limited requests from this network. Please try again later.",
  noRelease: "There is no release yet.",
  error: "The latest version could not be loaded.",
  releasePage: "Go to the release page",
  externalLink: "opens in a new tab",
  testerTitle: "CPS test",
  padIdle: "Click here to start",
  padRunning: "Keep clicking",
  padDone: "Test finished",
  padLabel: "Click area for the CPS test, only mouse clicks count",
  cpsLabel: "Clicks per second",
  timeLeft: "{s} s left",
  resultText: "Result: {cps} CPS ({n} clicks in 5 seconds)",
  testHint: "The test starts with the first click and lasts 5 seconds. Only left mouse button clicks count, the keyboard does not.",
  reset: "Reset",
};

export function pickLang(param: string | null, navigatorLang: string): Lang {
  if (param === "de" || param === "en") {
    return param;
  }
  return navigatorLang.toLowerCase().startsWith("de") ? "de" : "en";
}

export function texts(lang: Lang): Texts {
  return lang === "de" ? de : en;
}

/** Ersetzt `{name}` durch den Wert. Unbekannte Platzhalter bleiben stehen. */
export function format(template: string, values: Readonly<Record<string, string>>): string {
  return template.replace(/\{(\w+)\}/g, (match, name: string) => values[name] ?? match);
}
