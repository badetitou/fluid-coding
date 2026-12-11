import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { ChainProgress } from './ChainProgress';

describe('ChainProgress', () => {
  it('renders nothing without children', () => {
    expect(renderToStaticMarkup(<ChainProgress task={{}} />)).toBe('');
  });
  it('renders text with an accessible name and a truncated current title', () => {
    const html = renderToStaticMarkup(
      <ChainProgress
        task={{
          childCounts: { total: 2, done: 0, inProgress: 1 },
          childItems: [{ key: 'local:1', number: 1, title: 'A very long title '.repeat(10), status: 'in_progress' }],
        }}
      />,
    );
    expect(html).toContain('aria-label="Sub-task chain: 0 of 2 done, 1 in progress');
    expect(html).toContain('truncate');
    expect(html).toContain('Now: #1');
  });
});
