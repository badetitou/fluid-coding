interface SegmentedOption<T extends string> {
  value: T;
  label: string;
  title: string;
}

interface SegmentedRowProps<T extends string> {
  label: string;
  ariaLabel: string;
  options: readonly SegmentedOption<T>[];
  value: T;
  onChange(value: T): void;
}

/** A labelled row of exclusive buttons, used for the small machine-level choices. */
export function SegmentedRow<T extends string>({
  label,
  ariaLabel,
  options,
  value,
  onChange,
}: SegmentedRowProps<T>) {
  return (
    <div className="setting-row">
      <span>{label}</span>
      <div className="segmented" role="group" aria-label={ariaLabel}>
        {options.map((option) => (
          <button
            key={option.value}
            type="button"
            className="filter-btn"
            data-active={value === option.value}
            aria-pressed={value === option.value}
            title={option.title}
            onClick={() => onChange(option.value)}
          >
            {option.label}
          </button>
        ))}
      </div>
    </div>
  );
}
