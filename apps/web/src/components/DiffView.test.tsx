import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { mockAnnotations } from '../mock/annotations';
import type { DiffLine, FileChange } from '../mock/data';
import type { AnnotationSource } from './diff/useDiffAnnotations';
import { DiffView } from './DiffView';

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

const tags: FileChange = {
  path: 'src/tags/applyTag.ts',
  status: 'modified',
  additions: 2,
  deletions: 1,
  lines: Array.from({ length: 9 }, (_, i): DiffLine => ({ kind: 'ctx', old: i + 1, new: i + 1, text: `line ${i + 1};` })),
};

const ready: AnnotationSource = { phase: 'ready', answers: [mockAnnotations], unavailable: 0 };

describe('DiffView', () => {
  it('puts the lines in one focusable scroll region and starts in scroll mode', () => {
    const markup = renderToStaticMarkup(<DiffView file={file} />);

    expect(markup).toContain('class="diff-body"');
    expect(markup).toContain('tabindex="0"');
    expect(markup).toContain('<div class="diff-content"');
    expect(markup).not.toContain('is-wrapped');
    expect(markup.match(/class="diff-code"/g)).toHaveLength(3);
    expect(markup).toContain('aria-label="Diff line layout"');
    expect(markup).toContain('aria-pressed="true">Scroll</button>');
    expect(markup).not.toContain('class="diff-notes');
  });

  it('keeps the tokens of a line', () => {
    expect(renderToStaticMarkup(<DiffView file={file} />)).toContain('<span class="tok tok-string">&quot;a very long line, wrapped&quot;</span>');
  });

  it('says so when a file has no lines', () => {
    expect(renderToStaticMarkup(<DiffView file={{ ...file, lines: [] }} />)).toContain('No lines to show');
  });

  it('draws a chip on its line and a collapsed fold over the unchanged range', () => {
    const markup = renderToStaticMarkup(<DiffView file={tags} source={ready} />);

    expect(markup).toContain('no linked test');
    expect(markup).toContain('aria-expanded="false"');
    expect(markup).toContain('show 4 unchanged lines');
    expect(markup).not.toContain('data-row="ctx:1"');
    expect(markup).toContain('data-row="ctx:4"');
    expect(markup).toContain('3 chips, 1 fold');
    // The chip on line 42 has no row in a 9-line diff: the header lists it.
    expect(markup).toContain('1 chip outside the changed lines');
    expect(markup).toContain('called by applyTagBatch');
  });

  it('shows every line of a file that changed since it was viewed', () => {
    const markup = renderToStaticMarkup(<DiffView file={tags} source={ready} changedSinceViewed />);
    expect(markup).toContain('data-row="ctx:1"');
    expect(markup).not.toContain('show 4 unchanged lines');
  });

  it('announces loading, a failure with a retry, and absence with its scope', () => {
    expect(renderToStaticMarkup(<DiffView file={file} source={{ phase: 'loading' }} />)).toContain('Loading annotations');
    const failed = renderToStaticMarkup(<DiffView file={file} source={{ phase: 'error', message: '503' }} />);
    expect(failed).toContain('role="alert"');
    expect(failed).toContain('Annotations unavailable: 503');
    expect(failed).toContain('Try again');
    expect(renderToStaticMarkup(<DiffView file={file} source={ready} />)).toContain('none found (callers within 3 hops)');
  });
});
