import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group';
import { SettingLabel, SettingRow } from './parts';

interface SegmentedOption<T extends string> {
  value: T;
  label: string;
  title: string;
}

interface SegmentedRowProps<T extends string> {
  label: string;
  description?: string;
  ariaLabel: string;
  options: readonly SegmentedOption<T>[];
  value: T;
  onChange(value: T): void;
}

/** A labelled row of exclusive choices (a Radix toggle group), used for the small machine-level settings. */
export function SegmentedRow<T extends string>({
  label,
  description,
  ariaLabel,
  options,
  value,
  onChange,
}: SegmentedRowProps<T>) {
  return (
    <SettingRow>
      <SettingLabel label={label} description={description} />
      <ToggleGroup
        type="single"
        variant="outline"
        size="sm"
        value={value}
        aria-label={ariaLabel}
        // Radix reports an empty value when the active item is pressed again: keep the choice.
        onValueChange={(next) => next && onChange(next as T)}
      >
        {options.map((option) => (
          <ToggleGroupItem key={option.value} value={option.value} title={option.title}>
            {option.label}
          </ToggleGroupItem>
        ))}
      </ToggleGroup>
    </SettingRow>
  );
}
