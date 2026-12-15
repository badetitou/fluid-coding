import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

import { catDatasetSchema, catTimelineErrorCodeSchema } from './index';

const path = resolve(dirname(fileURLToPath(import.meta.url)), '../../../fixtures/contracts/cat-timeline.json');
const expected = (JSON.parse(readFileSync(path, 'utf8')) as { expected: Record<string, unknown> }).expected;

describe('CAT timeline dataset', () => {
  it('reads the fixture dataset the Rust mapper produces', () => {
    const data = catDatasetSchema.parse(expected);
    expect(data.v).toBe(2);
    expect(data.sessions).toHaveLength(2);
    expect(data.calls.length % 8).toBe(0);
  });

  it('lets fields it does not know pass through', () => {
    const data = catDatasetSchema.parse({ ...expected, future: 1 });
    expect((data as Record<string, unknown>)['future']).toBe(1);
  });

  it('rejects another version and a root key of the wrong kind', () => {
    expect(() => catDatasetSchema.parse({ ...expected, v: 3 })).toThrow();
    expect(() => catDatasetSchema.parse({ ...expected, calls: {} })).toThrow();
    const { sessions: _omitted, ...without } = expected;
    expect(() => catDatasetSchema.parse(without)).toThrow();
  });

  it('requires every root key, each of its own kind', () => {
    for (const key of Object.keys(expected)) {
      if (key === 'built') continue;
      const { [key]: _omitted, ...without } = expected;
      expect(() => catDatasetSchema.parse(without), `omit ${key}`).toThrow();
      const wrong = typeof expected[key] === 'string' ? 1 : 'x';
      expect(() => catDatasetSchema.parse({ ...expected, [key]: wrong }), `wrong ${key}`).toThrow();
    }
  });

  it('names the three refusal codes', () => {
    expect(catTimelineErrorCodeSchema.options).toEqual(['no_spans', 'no_timing', 'out_of_range']);
  });
});
