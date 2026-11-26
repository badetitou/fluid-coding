import { describe, expect, it } from 'vitest';
import { summarizeWarnings } from './taskWarnings';

describe('summarizeWarnings', () => {
  it('is empty without warnings', () => {
    expect(summarizeWarnings([])).toEqual({ count: 0, headline: '', rows: [] });
  });

  it('names the file and strips the echoed path from the message', () => {
    const path = '.claude/issues/1-demo-videos.md';
    const summary = summarizeWarnings([
      { path, message: `issue \`${path}\`: unknown task status \`parked\`; loaded as todo` },
      { path, message: `second problem` },
    ]);
    expect(summary.headline).toBe('2 problems in 1 issue file');
    expect(summary.rows[0]).toMatchObject({
      file: '1-demo-videos.md',
      message: 'unknown task status `parked`; loaded as todo',
    });
    expect(summary.rows.map((row) => row.id)).toEqual([`${path}#0`, `${path}#1`]);
  });

  it('marks a malformed file as invalid', () => {
    const path = '.claude/issues/7-broken.md';
    const [row] = summarizeWarnings([
      { path, message: `invalid issue \`${path}\`: local issue has no frontmatter` },
    ]).rows;
    expect(row?.message).toBe('invalid: local issue has no frontmatter');
  });
});
