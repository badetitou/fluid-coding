import type { ChecksState } from '@fluid-coding/contracts';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { taskCheckFixtures } from './taskChecks/fixtures';
import { TaskChecksIcon } from './TaskChecksIcon';

const render = (state: ChecksState | undefined): string =>
  renderToStaticMarkup(<TaskChecksIcon state={state} />);

describe('TaskChecksIcon', () => {
  it('draws a labelled green check, red cross and animated blue circle', () => {
    const success = render(taskCheckFixtures['github:o/r#1']);
    expect(success).toContain('data-glyph="check" data-tone="good"');
    expect(success).toContain('aria-label="CI checks passed"');
    expect(success).toContain('title="CI checks passed"');
    expect(success).toContain('<path d="m5 13 4 4L19 7"');

    const failure = render(taskCheckFixtures['github:o/r#2']);
    expect(failure).toContain('data-glyph="cross" data-tone="bad"');
    expect(failure).toContain('aria-label="CI checks failed"');
    expect(failure).toContain('title="CI checks failed"');

    const pending = render(taskCheckFixtures['github:o/r#3']);
    expect(pending).toContain('data-glyph="spinner" data-tone="pending"');
    expect(pending).toContain('aria-label="CI checks running"');
    expect(pending).toContain('<circle cx="12" cy="12" r="8"');
  });

  it('draws nothing for no checks, no linked request or no data', () => {
    expect(render(taskCheckFixtures['github:o/r#4'])).toBe('');
    expect(render(taskCheckFixtures['github:o/r#5'])).toBe('');
    expect(render(undefined)).toBe('');
  });
});
