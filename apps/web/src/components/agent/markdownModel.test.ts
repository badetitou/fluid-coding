import { describe, expect, it } from 'vitest';
import { parseBlocks, parseInline, safeHref } from './markdownModel';

describe('parseBlocks', () => {
  it('reads headings by level and keeps their inline text', () => {
    expect(parseBlocks('## Plan **now**')).toEqual([{
      kind: 'heading', level: 2,
      children: [{ kind: 'text', text: 'Plan ' }, { kind: 'strong', children: [{ kind: 'text', text: 'now' }] }],
    }]);
  });

  it('reads bullet and numbered lists, with indented continuation lines', () => {
    const blocks = parseBlocks('- first\n  more\n- second\n\n3. three\n4. four');
    expect(blocks).toEqual([
      { kind: 'list', ordered: false, start: 1, items: [
        [{ kind: 'text', text: 'first' }, { kind: 'break' }, { kind: 'text', text: 'more' }],
        [{ kind: 'text', text: 'second' }],
      ] },
      { kind: 'list', ordered: true, start: 3, items: [
        [{ kind: 'text', text: 'three' }],
        [{ kind: 'text', text: 'four' }],
      ] },
    ]);
  });

  it('keeps fenced code verbatim, without reading its Markdown', () => {
    expect(parseBlocks('```ts\nconst a = **b**;\n# not a heading\n```')).toEqual([
      { kind: 'code', text: 'const a = **b**;\n# not a heading' },
    ]);
  });

  it('runs an unclosed fence to the end, so a streaming reply still reads', () => {
    expect(parseBlocks('```\nline one\nline two')).toEqual([{ kind: 'code', text: 'line one\nline two' }]);
  });

  it('joins consecutive lines into one paragraph and splits on blank lines', () => {
    expect(parseBlocks('one\ntwo\n\nthree')).toEqual([
      { kind: 'paragraph', children: [{ kind: 'text', text: 'one' }, { kind: 'break' }, { kind: 'text', text: 'two' }] },
      { kind: 'paragraph', children: [{ kind: 'text', text: 'three' }] },
    ]);
  });

  it('normalises CRLF line endings', () => {
    expect(parseBlocks('a\r\nb')).toEqual(parseBlocks('a\nb'));
  });

  it('returns no blocks for empty text', () => {
    expect(parseBlocks('')).toEqual([]);
  });
});

describe('parseInline', () => {
  it('reads bold, italic and inline code', () => {
    expect(parseInline('a **b** *c* `d`')).toEqual([
      { kind: 'text', text: 'a ' },
      { kind: 'strong', children: [{ kind: 'text', text: 'b' }] },
      { kind: 'text', text: ' ' },
      { kind: 'em', children: [{ kind: 'text', text: 'c' }] },
      { kind: 'text', text: ' ' },
      { kind: 'code', text: 'd' },
    ]);
  });

  it('keeps unmatched markers as literal text', () => {
    expect(parseInline('5 * 3 and `open')).toEqual([{ kind: 'text', text: '5 * 3 and `open' }]);
  });

  it('does not italicise underscores inside identifiers', () => {
    expect(parseInline('use my_var_name here')).toEqual([{ kind: 'text', text: 'use my_var_name here' }]);
  });

  it('turns a link with a web target into an anchor', () => {
    expect(parseInline('see [the docs](https://example.com/a "title")')).toEqual([
      { kind: 'text', text: 'see ' },
      { kind: 'link', href: 'https://example.com/a', children: [{ kind: 'text', text: 'the docs' }] },
    ]);
  });

  it('keeps the label of a link with an unsafe target and drops the link', () => {
    expect(parseInline('[click](javascript:alert)')).toEqual([{ kind: 'text', text: 'click' }]);
  });

  it('links a bare web URL', () => {
    expect(parseInline('go to https://example.com.')).toEqual([
      { kind: 'text', text: 'go to ' },
      { kind: 'link', href: 'https://example.com/', children: [{ kind: 'text', text: 'https://example.com' }] },
      { kind: 'text', text: '.' },
    ]);
  });

  it('keeps raw HTML as text instead of markup', () => {
    expect(parseInline('<img src=x onerror=alert(1)> **bold**')).toEqual([
      { kind: 'text', text: '<img src=x onerror=alert(1)> ' },
      { kind: 'strong', children: [{ kind: 'text', text: 'bold' }] },
    ]);
  });
});

describe('safeHref', () => {
  it('allows http, https and mailto', () => {
    expect(safeHref('https://a.test/x')).toBe('https://a.test/x');
    expect(safeHref('http://a.test')).toBe('http://a.test/');
    expect(safeHref('mailto:someone@example.com')).toBe('mailto:someone@example.com');
  });

  it('rejects script, data and relative targets', () => {
    expect(safeHref('javascript:alert(1)')).toBeNull();
    expect(safeHref('data:text/html,hi')).toBeNull();
    expect(safeHref('/relative/path')).toBeNull();
  });
});
