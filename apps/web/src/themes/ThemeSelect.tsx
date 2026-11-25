import type { ChangeEvent } from 'react';
import type { ThemeId } from '@fluid-coding/contracts';
import { resolveThemeId } from './applyTheme';
import { themeOptions } from './definitions';

interface ThemeSelectProps {
  value: ThemeId;
  onChange(id: ThemeId): void;
}

/** Compact theme picker with a three-stop swatch previewing the draft selection. */
export function ThemeSelect({ value, onChange }: ThemeSelectProps) {
  return (
    <label className="theme-select">
      <span className="theme-select-label">Theme</span>
      <span className="theme-select-control">
        <span className="theme-swatch" data-preview={value} aria-hidden="true">
          <i />
          <i />
          <i />
        </span>
        <select
          className="field-select theme-select-input"
          aria-label="Interface theme"
          value={value}
          onChange={(event: ChangeEvent<HTMLSelectElement>) =>
            onChange(resolveThemeId(event.target.value))
          }
        >
          {themeOptions.map((option) => (
            <option key={option.id} value={option.id}>
              {option.label}
            </option>
          ))}
        </select>
      </span>
    </label>
  );
}
