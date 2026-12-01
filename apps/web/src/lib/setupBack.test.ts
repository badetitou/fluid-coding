import { describe, expect, it } from 'vitest';
import { setupBackTarget } from './setupBack';

describe('setupBackTarget', () => {
  it('goes Home when a project exists', () => expect(setupBackTarget(true)).toBe('/'));
  it('goes to welcome otherwise', () => expect(setupBackTarget(false)).toBe('/welcome'));
});
