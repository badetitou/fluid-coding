import { useId, type ReactNode } from 'react';
import type { Tag } from '@fluid-coding/contracts';

// One mark per pattern cue (`Tag.pattern`), drawn over the tag's colour on a 5 x 5 tile, so a tag is
// never told apart by colour alone. Hollow means inherited, filled means owned (the map mock's convention).
const MARKS: ReactNode[] = [
  null,
  <path key="diagonal" d="M0 5L5 0" strokeWidth="1.2" />,
  <circle key="dots" cx="2.5" cy="2.5" r="1" />,
  <path key="cross" d="M0 2.5H5M2.5 0V5" strokeWidth="1" />,
  <path key="lines" d="M0 2.5H5" strokeWidth="1.5" />,
  <g key="checker">
    <rect width="2.5" height="2.5" />
    <rect x="2.5" y="2.5" width="2.5" height="2.5" />
  </g>,
];

interface TagSwatchProps {
  tag: Pick<Tag, 'color' | 'pattern'>;
  /** Inherited tags are drawn as a ring; owned tags are filled with the pattern. */
  hollow?: boolean;
  size?: number;
}

export function TagSwatch({ tag, hollow = false, size = 14 }: TagSwatchProps) {
  const id = `tag-pattern-${useId().replace(/[^a-zA-Z0-9]/g, '')}`;
  const colour = `var(--tag-${tag.color})`;
  return (
    <svg className="tag-swatch" width={size} height={size} viewBox="0 0 20 20" aria-hidden="true" focusable="false">
      <defs>
        <pattern id={id} width="5" height="5" patternUnits="userSpaceOnUse">
          <rect width="5" height="5" fill={colour} />
          <g stroke="var(--bg-2)" fill="var(--bg-2)" opacity="0.85">
            {MARKS[tag.pattern % MARKS.length]}
          </g>
        </pattern>
      </defs>
      <circle
        cx="10"
        cy="10"
        r="8"
        fill={hollow ? 'var(--bg-2)' : `url(#${id})`}
        stroke={colour}
        strokeWidth={hollow ? 3 : 2}
      />
    </svg>
  );
}
