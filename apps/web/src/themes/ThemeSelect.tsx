import type { ThemeId } from '@fluid-coding/contracts';
import { Label } from '@/components/ui/label';
import { OptionSelect } from '../settings/parts';
import { resolveThemeId } from './applyTheme';
import { themeOptions } from './definitions';

interface ThemeSelectProps {
  value: ThemeId;
  onChange(id: ThemeId): void;
}

const swatch =
  'inline-flex h-[22px] w-[26px] shrink-0 items-end gap-0.5 rounded-sm border bg-[var(--bg)] p-[3px] [&>i]:h-full [&>i]:flex-1 [&>i]:rounded-[1px] [&>i:nth-child(1)]:bg-[var(--gradient-start,var(--teal))] [&>i:nth-child(2)]:bg-[var(--gradient-mid,var(--violet))] [&>i:nth-child(3)]:bg-[var(--gradient-end,var(--green))]';

/** Compact theme picker with a three-stop swatch previewing the draft selection. */
export function ThemeSelect({ value, onChange }: ThemeSelectProps) {
  return (
    <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-1.5 py-1.5">
      <Label htmlFor="theme-select" className="text-sm font-normal">Theme</Label>
      <span className="flex items-center gap-2">
        <span className={swatch} data-preview={value} aria-hidden="true">
          <i />
          <i />
          <i />
        </span>
        <OptionSelect
          id="theme-select"
          ariaLabel="Interface theme"
          value={value}
          options={themeOptions}
          onChange={(id) => onChange(resolveThemeId(id))}
        />
      </span>
    </div>
  );
}
