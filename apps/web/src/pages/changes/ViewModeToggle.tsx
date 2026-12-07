import type { ChangesViewMode } from '@fluid-coding/contracts';

const modes: ChangesViewMode[] = ['list', 'tree'];

interface ViewModeToggleProps {
  mode: ChangesViewMode;
  onChange(mode: ChangesViewMode): void;
}

export function ViewModeToggle({ mode, onChange }: ViewModeToggleProps) {
  return (
    <div className="segmented" role="group" aria-label="Changes view mode">
      {modes.map((option) => (
        <button
          key={option}
          type="button"
          className="filter-btn"
          data-active={mode === option}
          aria-pressed={mode === option}
          title={option === 'list' ? 'One row per changed file' : 'Group files by folder'}
          onClick={() => onChange(option)}
        >
          {option === 'list' ? 'List' : 'Tree'}
        </button>
      ))}
    </div>
  );
}
