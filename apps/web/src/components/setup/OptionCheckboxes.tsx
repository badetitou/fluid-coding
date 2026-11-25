interface Option {
  value: string;
  label: string;
}

interface OptionCheckboxesProps {
  legend: string;
  options: readonly Option[];
  selected: readonly string[];
  onChange(values: string[]): void;
}

export function OptionCheckboxes({ legend, options, selected, onChange }: OptionCheckboxesProps) {
  const toggle = (value: string) =>
    onChange(selected.includes(value) ? selected.filter((item) => item !== value) : [...selected, value]);

  return (
    <div role="group" aria-label={legend}>
      <p className="eyebrow">{legend}</p>
      {options.length ? (
        options.map((option) => (
          <label key={option.value} className="language-row">
            <input
              type="checkbox"
              checked={selected.includes(option.value)}
              onChange={() => toggle(option.value)}
            />
            <span className="language-name">
              <strong>{option.label}</strong>
              <code>{option.value}</code>
            </span>
          </label>
        ))
      ) : (
        <p className="panel-note">No options are available from the registry yet.</p>
      )}
    </div>
  );
}
