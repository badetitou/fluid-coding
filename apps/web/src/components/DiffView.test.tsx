import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import type { FileChange } from '../mock/data';
import { DiffContent, DiffView } from './DiffView';

const file: FileChange = {
  path: 'src/example.ts',
  status: 'modified',
  additions: 1,
  deletions: 1,
  lines: [
    { kind: 'hunk', text: '@@ -1,2 +1,2 @@' },
    { kind: 'ctx', old: 1, new: 1, text: 'const value = 1;' },
    { kind: 'del', old: 2, text: 'const long = "a very long line";' },
    { kind: 'add', new: 2, text: 'const long = "a very long line, wrapped";' },
  ],
};

describe('DiffView', () => {
  it('puts all lines in one scroll container and starts in scroll mode', () => {
    const markup = renderToStaticMarkup(<DiffView file={file} />);

    expect(markup).toContain('class="diff-body"><div class="diff-content">');
    expect(markup).not.toContain('is-wrapped');
    expect(markup.match(/class="diff-code"/g)).toHaveLength(3);
    expect(markup).toContain('aria-label="Diff line layout"');
    expect(markup).toContain('aria-pressed="true">Scroll</button>');
    expect(markup).toContain('aria-pressed="false">Wrap</button>');
  });

  it('marks the same lines for wrapping without changing their content', () => {
    const markup = renderToStaticMarkup(<DiffContent file={file} wrap />);

    expect(markup).toContain('class="diff-content is-wrapped"');
    expect(markup).toContain('@@ -1,2 +1,2 @@');
    expect(markup).toContain('<span class="tok tok-string">&quot;a very long line, wrapped&quot;</span>');
    expect(markup.match(/class="diff-code"/g)).toHaveLength(3);
  });
});
