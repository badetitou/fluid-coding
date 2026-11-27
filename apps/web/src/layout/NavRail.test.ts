import { describe, expect, it } from 'vitest';
import railCss from '../styles.css?raw';
import { navMarkNames } from './NavMark';
import { bottomNavItems, navItems, navItemsFor } from './NavRail';

describe('primary navigation', () => {
  it('keeps setup, agents and the bottom settings action out of primary items', () => {
    expect(navItems.some((item) => item.to === '/setup')).toBe(false);
    expect(navItems.some((item) => item.label === 'Setup')).toBe(false);
    expect(navItems.some((item) => item.to === '/settings')).toBe(false);
  });

  it('puts Teams in the bottom group directly above the Settings gear', () => {
    expect(bottomNavItems.map((item) => item.label)).toEqual(['Teams', 'Settings']);
    expect(bottomNavItems.map((item) => item.to)).toEqual(['/teams', '/settings']);
    expect(navItems.some((item) => item.to === '/teams')).toBe(false);
  });

  it('uses workspace counts for badges and does not invent agent notifications', () => {
    const items = navItemsFor({ changedFiles: 4, proposedTags: 2 });

    expect(items.find((item) => item.to === '/changes')?.badge).toBe(4);
    expect(items.find((item) => item.to === '/tags')?.badge).toBe(2);
    expect(items.some((item) => item.to === '/agents')).toBe(false);
  });
});

describe('navigation rail icons', () => {
  it('gives every destination its own named glyph', () => {
    const marks = [...navItems, ...bottomNavItems].map((item) => item.mark);

    expect(new Set(marks).size).toBe(marks.length);
    for (const mark of marks) expect(navMarkNames).toContain(mark);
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
