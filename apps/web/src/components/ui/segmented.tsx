import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group';
import { cn } from '@/lib/utils';

export interface SegmentedOption<T extends string> {
  value: T;
  label: string;
  title?: string;
}

interface SegmentedProps<T extends string> {
  value: T;
  options: readonly SegmentedOption<T>[];
  label: string;
  onChange(value: T): void;
  className?: string;
}

/** A single-choice switch (list/tree, scroll/wrap): a Radix ToggleGroup that never ends up with no value. */
export function Segmented<T extends string>({ value, options, label, onChange, className }: SegmentedProps<T>) {
  return (
    <ToggleGroup
      type="single"
      value={value}
      aria-label={label}
      size="sm"
      className={cn('gap-0.5 rounded-md border bg-background p-0.5', className)}
      onValueChange={(next) => {
        if (next) onChange(next as T);
      }}
    >
      {options.map((option) => (
        <ToggleGroupItem
          key={option.value}
          value={option.value}
          title={option.title}
          className="h-7 rounded-sm px-3 text-muted-foreground data-[state=on]:bg-primary/15 data-[state=on]:text-primary"
        >
          {option.label}
        </ToggleGroupItem>
      ))}
    </ToggleGroup>
  );
}
