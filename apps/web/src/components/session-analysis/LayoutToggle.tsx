import type { LayoutDirection } from '@fluid-coding/contracts';

interface LayoutToggleProps {
  direction: LayoutDirection;
  onChange: (direction: LayoutDirection) => void;
}

/** Which way the trace tree grows: children under their parent, or to its right. */
export function LayoutToggle({ direction, onChange }: LayoutToggleProps) {
  return (
    <div className="segmented trace-layout" role="group" aria-label="Trace layout">
      <button
        type="button"
        aria-pressed={direction === 'down'}
        title="Children under their parent"
        onClick={() => onChange('down')}
      >
        ↓ Down
      </button>
      <button
        type="button"
        aria-pressed={direction === 'right'}
        title="Children to the right of their parent"
        onClick={() => onChange('right')}
      >
        → Right
      </button>
    </div>
  );
}
