import type { TagsMapMode } from '@fluid-coding/contracts';
import { SEEDS, type Seed } from './model';

interface ToolbarProps {
  seed: Seed;
  mode: TagsMapMode;
  showChanges: boolean;
  /** While the first answer is not here yet, the controls wait. */
  disabled: boolean;
  onSeed: (seed: Seed) => void;
  onMode: (mode: TagsMapMode) => void;
  onChanges: (on: boolean) => void;
}

const MODES: readonly { id: TagsMapMode; label: string }[] = [
  { id: 'containment', label: 'Group by containment' },
  { id: 'tag', label: 'Group by tag' },
];

/** Seed, "Show changes" and the grouping display setting. */
export function MapToolbar({ seed, mode, showChanges, disabled, onSeed, onMode, onChanges }: ToolbarProps) {
  return (
    <div className="map-bar" role="toolbar" aria-label="Map options">
      <label className="map-field">
        Seed
        <select value={seed} disabled={disabled} onChange={(event) => onSeed(event.target.value as Seed)}>
          {SEEDS.map((option) => (
            <option key={option.id} value={option.id}>
              {option.label}
            </option>
          ))}
        </select>
      </label>
      <button
        type="button"
        className="btn btn-small"
        aria-pressed={showChanges}
        disabled={disabled}
        onClick={() => onChanges(!showChanges)}
      >
        Show changes
      </button>
      <div className="map-seg" role="group" aria-label="Grouping">
        {MODES.map((option) => (
          <button
            key={option.id}
            type="button"
            aria-pressed={mode === option.id}
            disabled={disabled}
            onClick={() => onMode(option.id)}
          >
            {option.label}
          </button>
        ))}
      </div>
    </div>
  );
}
