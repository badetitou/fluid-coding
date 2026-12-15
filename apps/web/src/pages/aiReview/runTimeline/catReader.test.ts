import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { readData } from '@evref-bl/coding-agent-timeline/data';

const path = fileURLToPath(new URL('../../../../../../fixtures/contracts/cat-timeline.json', import.meta.url));

describe('the served dataset against CAT own reader', () => {
  it('accepts the expected dataset of the shared fixture', () => {
    const { expected } = JSON.parse(readFileSync(path, 'utf8')) as { expected: unknown };
    expect(() => readData(expected)).not.toThrow();
  });
});
