import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { NowSkeleton } from './NowSkeleton';

describe('NowSkeleton', () => {
  it('renders six placeholder panels in a busy region', () => {
    const html = renderToStaticMarkup(<NowSkeleton />);
    expect(html).toContain('aria-busy="true"');
    expect(html.split('class="panel now-skel"')).toHaveLength(7);
  });

  it('keeps the numeric order of the two-column grid', () => {
    const html = renderToStaticMarkup(<NowSkeleton />);
    const orders = [...html.matchAll(/--o:(\d)/g)].map((match) => match[1]);
    expect(orders).toEqual(['1', '2', '4', '3', '5', '6']);
  });
});
