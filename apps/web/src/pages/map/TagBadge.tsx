import type { CSSProperties, ReactNode } from 'react';
import type { TagRef } from '@fluid-coding/contracts';
import { PATTERNS, badgeSegments, isHollow, lookOf, slicePath, tagPatternId, tagsSummary, type TagLooks } from './model';
import { useTagLooks } from './TagLooksContext';

/** One mark per pattern index: a different texture for each, so two tags never differ by hue alone. */
const MARKS: readonly (() => ReactNode)[] = [
  () => null,
  () => <path d="M0 5L5 0" strokeWidth="1.2" />,
  () => <circle cx="2.5" cy="2.5" r="1" />,
  () => <path d="M0 2.5H5M2.5 0V5" strokeWidth="1" />,
  () => <path d="M0 2.5H5" strokeWidth="1.5" />,
  () => (
    <>
      <rect width="2.5" height="2.5" />
      <rect x="2.5" y="2.5" width="2.5" height="2.5" />
    </>
  ),
];

/** The colour of the tag, set per element and read by `.tag-fill` and `.tag-stroke`. */
const hue = (looks: TagLooks, tagId: string) => ({ '--tag-c': lookOf(looks, tagId).color }) as CSSProperties;

/** The fill patterns of the tags in view; one hidden SVG, referenced by id from every badge and swatch. */
export function TagPatterns({ tagIds }: { tagIds: readonly string[] }) {
  const looks = useTagLooks();
  return (
    <svg className="map-defs" width="0" height="0" aria-hidden="true" focusable="false">
      <defs>
        {tagIds.map((tagId) => {
          const Mark = MARKS[lookOf(looks, tagId).pattern % PATTERNS] ?? MARKS[0];
          return (
            <pattern key={tagId} id={tagPatternId(tagId)} width="5" height="5" patternUnits="userSpaceOnUse">
              <rect className="tag-fill" width="5" height="5" style={hue(looks, tagId)} />
              <g className="tag-mark">{Mark?.()}</g>
            </pattern>
          );
        })}
      </defs>
    </svg>
  );
}

/** A dot for one tag: filled with its pattern when own, a ring when inherited. */
export function TagSwatch({ tag, size = 14 }: { tag: TagRef; size?: number }) {
  const looks = useTagLooks();
  const hollow = isHollow(tag);
  return (
    <svg className="map-swatch" width={size} height={size} viewBox="0 0 20 20" aria-hidden="true" focusable="false">
      <circle
        className="tag-stroke"
        style={hue(looks, tag.tagId)}
        cx="10"
        cy="10"
        r="8"
        fill={hollow ? 'var(--bg-2)' : `url(#${tagPatternId(tag.tagId)})`}
        strokeWidth={hollow ? 3 : 2}
      />
    </svg>
  );
}

/** The badge of a box: up to three tags as slices, the rest as `+N`; hollow slices are inherited. */
export function TagBadge({ tags }: { tags: readonly TagRef[] }) {
  const looks = useTagLooks();
  const { shown, more } = badgeSegments(tags);
  return (
    <>
      <svg viewBox="0 0 20 20" role="img" aria-label={tagsSummary(tags, looks)}>
        {shown.length === 1 && shown[0] ? (
          <circle
            className="tag-stroke"
            style={hue(looks, shown[0].tagId)}
            cx="10"
            cy="10"
            r="8"
            fill={isHollow(shown[0]) ? 'var(--bg-2)' : `url(#${tagPatternId(shown[0].tagId)})`}
            strokeWidth={isHollow(shown[0]) ? 3 : 2}
          />
        ) : (
          shown.map((tag, index) => (
            <path
              key={tag.tagId}
              className="tag-stroke"
              style={hue(looks, tag.tagId)}
              d={slicePath(index, shown.length)}
              fill={isHollow(tag) ? 'var(--bg-2)' : `url(#${tagPatternId(tag.tagId)})`}
              strokeWidth={isHollow(tag) ? 2.4 : 1}
              strokeLinejoin="round"
            />
          ))
        )}
      </svg>
      {more > 0 ? <span className="map-bdg-more">+{more}</span> : null}
    </>
  );
}
