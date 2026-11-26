import { describe, expect, it } from 'vitest';
import type { Glyph } from '../mock/data';
import { nonSourceCount, visibleSymbols } from './structure';

const glyphs: Glyph[] = [
  { key: 'a', name: 'A', kind: 'class', file: 'src/a.ts', tags: [] },
  { key: 't', name: 'T', kind: 'class', file: 'src/a.test.ts', tags: [], role: 'test' },
  { key: 'b', name: 'B', kind: 'method', file: 'build.rs', tags: [], role: 'build-script' },
];

describe('symbol list filter', () => {
  it('hides server-classified tests and build scripts by default', () => {
    expect(visibleSymbols(glyphs, false).map((glyph) => glyph.key)).toEqual(['a']);
    expect(nonSourceCount(glyphs)).toBe(2);
  });

  it('shows everything when included', () => {
    expect(visibleSymbols(glyphs, true)).toHaveLength(3);
  });
});
