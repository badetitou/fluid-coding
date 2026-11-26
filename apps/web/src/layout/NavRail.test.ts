import { describe, expect, it } from 'vitest';
import railCss from '../styles.css?raw';
import { navItems, navItemsFor } from './NavRail';

describe('primary navigation', () => {
  it('keeps setup, agents and the bottom settings action out of primary items', () => {
    expect(navItems.some((item) => item.to === '/setup')).toBe(false);
    expect(navItems.some((item) => item.label === 'Setup')).toBe(false);
    expect(navItems.some((item) => item.to === '/settings')).toBe(false);
  });

  it('uses workspace counts for badges and does not invent agent notifications', () => {
    const items = navItemsFor({ changedFiles: 4, proposedTags: 2 });

    expect(items.find((item) => item.to === '/changes')?.badge).toBe(4);
    expect(items.find((item) => item.to === '/tags')?.badge).toBe(2);
    expect(items.some((item) => item.to === '/agents')).toBe(false);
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
    expect(railCss).toMatch(/\.mark-settings \{ width: calc\(var\(--rail-icon\) \+ 2px\)/);
  });
});
