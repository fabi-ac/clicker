import type { ErrorCode, StopReason } from "../bridge";
import type { Language } from "../language";
import { de, type Texts } from "./de";
import { en } from "./en";

export type { Texts };

export function texts(language: Language): Texts {
  return language === "De" ? de : en;
}

/** Ersetzt `{name}` durch den Wert. Unbekannte Platzhalter bleiben stehen. */
export function format(template: string, values: Readonly<Record<string, string>>): string {
  return template.replace(/\{(\w+)\}/g, (match, name: string) => values[name] ?? match);
}

export function errorText(t: Texts, code: ErrorCode): string {
  return t[`error${code}`];
}

/** Zusatz zu "Gestoppt". Ein Stopp durch den Nutzer braucht keinen. */
export function stopDetail(t: Texts, reason: StopReason): string | null {
  return reason === "User" ? null : t[`stop${reason}`];
}
