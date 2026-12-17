export interface Option<T extends string> {
  value: T;
  label: string;
}

interface Props<T extends string> {
  name: string;
  label: string;
  options: readonly Option<T>[];
  value: T;
  onChange: (value: T) => void;
  small?: boolean;
}

/** Auswahl aus wenigen Optionen. Native Radios, damit Pfeiltasten und Screenreader funktionieren. */
export function Segmented<T extends string>({ name, label, options, value, onChange, small }: Props<T>) {
  return (
    <div role="radiogroup" aria-label={label} className={small ? "seg seg-sm" : "seg"}>
      {options.map((option) => (
        <label key={option.value} className="seg-item">
          <input
            type="radio"
            name={name}
            value={option.value}
            checked={option.value === value}
            onChange={() => onChange(option.value)}
          />
          {option.label}
        </label>
      ))}
    </div>
  );
}
