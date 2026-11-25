import { describe, expect, it } from 'vitest';
import { navItems } from './NavRail';

describe('primary navigation', () => {
  it('does not expose first-run setup as a primary tab', () => {
    expect(navItems.some((item) => item.to === '/setup')).toBe(false);
    expect(navItems.some((item) => item.label === 'Setup')).toBe(false);
    expect(navItems.some((item) => item.to === '/settings')).toBe(true);
  });
});
