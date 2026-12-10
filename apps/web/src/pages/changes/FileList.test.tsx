import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';
import type { FileChange } from '../../mock/data';
import { FileList } from './FileList';
import { ProgressSummary } from './ProgressSummary';

const longPath = 'apps/web/src/features/a/very/long/path/to/one-file-that-needs-ellipsis-and-more-words.ts';
const file = (path: string): FileChange => ({ path, status: 'modified', additions: 1, deletions: 0, lines: [] });

describe('FileList', () => {
  it('renders a labelled checkbox per file and marks changed rows', () => {
    const html = renderToStaticMarkup(
      <FileList
        files={[file('a.ts'), file(longPath)]}
        selectedPath="a.ts"
        statuses={new Map([['a.ts', 'viewed'], [longPath, 'changed']])}
        onSelect={vi.fn()}
        onToggle={vi.fn()}
      />,
    );
    expect(html).toContain('aria-label="Viewed: a.ts"');
    expect(html).toContain(`title="${longPath}"`);
    expect(html).toContain('data-progress="changed"');
    expect(html).toContain('>changed<');
    expect(html.match(/aria-checked="true"/g)).toHaveLength(1);
  });
});

describe('ProgressSummary', () => {
  const counts = { total: 4, unviewed: 1, viewed: 1, skimmed: 1, changed: 1, done: 2 };
  const render = (over: Partial<Parameters<typeof ProgressSummary>[0]>) =>
    renderToStaticMarkup(
      <ProgressSummary counts={counts} loading={false} error={null} recovered={false} onNext={vi.fn()} onRetry={vi.fn()} {...over} />,
    );

  it('shows counters and the n shortcut', () => {
    const html = render({});
    expect(html).toContain('2 / 4 viewed');
    expect(html).toMatch(/<kbd[^>]*>n<\/kbd>/);
  });

  it('shows loading, error with retry, and a recovered note', () => {
    expect(render({ loading: true })).toContain('Loading progress');
    expect(render({ error: 'boom' })).toContain('Retry');
    expect(render({ recovered: true })).toContain('set aside');
  });

  it('disables next when nothing is left', () => {
    const html = render({ counts: { ...counts, unviewed: 0, changed: 0, viewed: 4, skimmed: 0, done: 4 } });
    expect(html).toContain('All viewed');
    expect(html).toContain('disabled');
  });
});
