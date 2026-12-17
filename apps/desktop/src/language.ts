export type Language = "De" | "En";
export type LanguageSetting = "System" | Language;

export function pickLanguage(setting: LanguageSetting, systemLocale: string): Language {
  if (setting !== "System") {
    return setting;
  }
  const primary = systemLocale.toLowerCase().split("-")[0];
  return primary === "de" ? "De" : "En";
}
