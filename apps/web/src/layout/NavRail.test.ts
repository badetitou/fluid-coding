import { describe, expect, it } from 'vitest';
import railCss from '../styles.css?raw';
import { navMarkNames } from './NavMark';
import { moreItems, settingsItem, stageItems } from './navModel';

const counts = { changedFiles: 0, proposedTags: 0 };

describe('navigation rail icons', () => {
  it('gives every destination its own named glyph', () => {
    const marks = [...stageItems(counts), ...moreItems(counts), settingsItem].map((item) => item.mark);

    expect(new Set(marks).size).toBe(marks.length);
    for (const mark of [...marks, 'more']) expect(navMarkNames).toContain(mark);
  });

  it('draws the glyphs as strokes scaled from the rail width', () => {
    expect(railCss).toMatch(/\.nav-mark \{[^}]*stroke: currentColor/);
    expect(railCss).not.toMatch(/\.mark-(now|structure|code|changes|tags|tasks|teams|settings)/);
  });
});

describe('navigation rail geometry', () => {
  it('never exceeds 36px and scales its marks from that width', () => {
    const railWidths = [...railCss.matchAll(/--rail:\s*(\d+(?:\.\d+)?)px/g)].map((match) =>
      Number(match[1]),
    );

    expect(railWidths.length).toBeGreaterThan(0);
    expect(Math.max(...railWidths)).toBeLessThanOrEqual(36);
    expect(railCss).toMatch(/--rail-icon:\s*calc\(var\(--rail\)\s*\/\s*2\)/);
  });
});
