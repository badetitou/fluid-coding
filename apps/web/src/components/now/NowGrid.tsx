import type { CSSProperties, ReactNode } from 'react';

/** Card positions (0-based, numeric order 1 to 6): Now = 1, 2, 4; Next = 3, 5, 6. */
const NOW_COLUMN = [0, 1, 3];
const NEXT_COLUMN = [2, 4, 5];

/** Numeric order for the one-column layout; the CSS reads it as `order: var(--o)`. */
function slotStyle(order: number): CSSProperties {
  return { '--o': order } as CSSProperties;
}

interface NowGridProps {
  /** The six cards in numeric order 1 to 6. */
  slots: ReactNode[];
}

/** Two columns when the content area is wide enough (container query), otherwise one column in order. */
export function NowGrid({ slots }: NowGridProps) {
  return (
    <div className="now-grid">
      {[NOW_COLUMN, NEXT_COLUMN].map((column, index) => (
        <div className="now-col" key={index}>
          {column.map((position) => (
            <div className="now-slot" key={position} style={slotStyle(position + 1)}>
              {slots[position]}
            </div>
          ))}
        </div>
      ))}
    </div>
  );
}
