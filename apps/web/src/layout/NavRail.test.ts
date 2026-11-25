import { describe, expect, it } from 'vitest';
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
