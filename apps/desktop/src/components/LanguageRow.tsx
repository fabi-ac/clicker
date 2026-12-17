import type { Texts } from "../i18n";
import type { LanguageSetting } from "../language";
import { Segmented } from "./Segmented";

interface Props {
  value: LanguageSetting;
  t: Texts;
  onChange: (value: LanguageSetting) => void;
}

export function LanguageRow({ value, t, onChange }: Props) {
  return (
    <div className="flex h-[22px] items-center justify-between">
      <span className="caption">{t.language}</span>
      <Segmented
        small
        name="language"
        label={t.language}
        value={value}
        onChange={onChange}
        options={[
          { value: "System", label: t.langSystem },
          { value: "De", label: t.langDe },
          { value: "En", label: t.langEn },
        ]}
      />
    </div>
  );
}
