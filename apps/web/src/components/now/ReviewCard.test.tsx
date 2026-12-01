import { renderToStaticMarkup } from 'react-dom/server';
import { MemoryRouter } from 'react-router-dom';
import type { Now } from '@fluid-coding/contracts';
import { describe, expect, it } from 'vitest';
import { ReviewCard } from './ReviewCard';

type Patches = Now['toReview']['patches'];

const items: Patches['items'] = [
  { id: 'p-1', taskKey: 'local:1', branch: '1-recording', summary: 'Add recording script', fileCount: 2 },
  { id: 'p-2', taskKey: 'local:2', branch: null, summary: 'Persist tasks', fileCount: 1 },
  { id: 'p-3', taskKey: 'local:1', branch: '1-recording', summary: 'Document prerequisites', fileCount: 1 },
];

function render(patches: Patches, applyingId: string | null = null): string {
  return renderToStaticMarkup(
    <MemoryRouter>
      <ReviewCard patches={patches} applyingId={applyingId} onApply={() => undefined} />
    </MemoryRouter>,
  );
}

describe('ReviewCard', () => {
  it('renders the positive empty state and the deferred checks line', () => {
    const html = render({ count: 0, items: [] });
    expect(html).toContain('Nothing waiting for review.');
    expect(html).toContain('now-empty-good');
    expect(html).toContain('checks: main checkout (worktree checks not available yet)');
    expect(html).not.toContain('Review</a>');
  });

  it('anchors the card with the to-review id and the marker', () => {
    const html = render({ count: 0, items: [] });
    expect(html).toContain('id="now-to-review"');
    expect(html).toContain('<span class="now-marker">4</span>');
    expect(html).toContain('0 patches');
  });

  it('groups patches under their task key in first-seen order', () => {
    const html = render({ count: 3, items: items });
    const first = html.indexOf('Add recording script');
    const second = html.indexOf('Persist tasks');
    const third = html.indexOf('Document prerequisites');
    expect(html.indexOf('>local:1<')).toBeLessThan(first);
    expect(first).toBeLessThan(third);
    expect(third).toBeLessThan(html.indexOf('>local:2<'));
    expect(second).toBeGreaterThan(html.indexOf('>local:2<'));
    expect(html.match(/now-group-key/g)).toHaveLength(2);
    expect(html).toContain('3 patches');
    expect(html).toContain('2 files');
    expect(html).toContain('1 file<');
  });

  it('links each patch to the changes page for its task branch, encoded', () => {
    const html = render({
      count: 1,
      items: [{ id: 'p-1', taskKey: 'local:1', branch: 'feat/a b', summary: 'S', fileCount: 1 }],
    });
    expect(html).toContain('href="/changes?review=feat%2Fa%20b"');
  });

  it('shows the hidden count when more patches exist than items served', () => {
    const html = render({ count: 7, items: items });
    expect(html).toContain('+4 more');
    expect(render({ count: 3, items: items })).not.toContain('more</p>');
  });

  it('disables only the patch being applied and labels it', () => {
    const html = render({ count: 3, items: items }, 'p-2');
    expect(html).toContain('Applying…');
    expect(html.match(/Applying…/g)).toHaveLength(1);
    expect(html.match(/disabled=""/g)).toHaveLength(1);
  });
});
