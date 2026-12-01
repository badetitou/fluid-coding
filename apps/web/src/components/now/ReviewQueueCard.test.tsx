import { renderToStaticMarkup } from 'react-dom/server';
import { MemoryRouter } from 'react-router-dom';
import type { Now } from '@fluid-coding/contracts';
import { describe, expect, it } from 'vitest';
import { ReviewQueueCard } from './ReviewQueueCard';

type Queue = Now['reviewQueue'];

const emptyQueue: Queue = {
  proposedTags: { count: 0, items: [] },
  inReviewTasks: { count: 0, items: [] },
};

function render(queue: Queue): string {
  return renderToStaticMarkup(
    <MemoryRouter>
      <ReviewQueueCard queue={queue} />
    </MemoryRouter>,
  );
}

describe('ReviewQueueCard', () => {
  it('collapses to a single "Queue empty" line when both counts are zero', () => {
    const html = render(emptyQueue);
    expect(html).toContain('Queue empty');
    expect(html).toContain('class="now-marker" aria-hidden="true">5<');
    expect(html).not.toContain('Proposed tags');
    expect(html).not.toContain('<details');
  });

  it('shows the counted rows and the subtitle', () => {
    const html = render({
      proposedTags: {
        count: 2,
        items: [
          { id: 't1', targetKey: 'layer:index', targetName: 'layer:index', confidence: 0.82 },
          { id: 't2', targetKey: 'area:home', targetName: '', confidence: 0.5 },
        ],
      },
      inReviewTasks: { count: 1, items: [{ key: 'local:3', title: 'Accept parked status' }] },
    });
    expect(html).toContain('2 proposed tags · 1 in review');
    expect(html).toContain('Proposed tags');
    expect(html).toContain('Tasks in review');
    expect(html).toContain('<details');
    expect(html).toContain('layer:index');
    expect(html).toContain('area:home');
    expect(html).toContain('local:3');
    expect(html).toContain('Accept parked status');
    expect(html).toContain('Open tags <svg');
    expect(html).toContain('Open board <svg');
    expect(html).toContain('href="/tags"');
    expect(html).toContain('href="/board"');
    expect(html).toContain('href="/review/changes?task=local%3A3"');
    expect(html).toContain('class="text-link"');
  });

  it('renders confidence as a percentage with an inline bar width', () => {
    const html = render({
      proposedTags: {
        count: 1,
        items: [{ id: 't1', targetKey: 'k', targetName: 'layer:index', confidence: 0.82 }],
      },
      inReviewTasks: { count: 0, items: [] },
    });
    expect(html).toContain('82%');
    expect(html).toContain('style="width:82%"');
  });

  it('omits the confidence when the server has none', () => {
    const html = render({
      proposedTags: {
        count: 1,
        items: [{ id: 't1', targetKey: 'area:legacy', targetName: '', confidence: null }],
      },
      inReviewTasks: { count: 0, items: [] },
    });
    expect(html).toContain('area:legacy');
    expect(html).not.toContain('now-confidence');
    expect(html).not.toContain('now-bar');
  });

  it('shows "+N more" when the count exceeds the capped items', () => {
    const items = Array.from({ length: 5 }, (_, index) => ({
      id: `t${index}`,
      targetKey: `k${index}`,
      targetName: `target-${index}`,
      confidence: null,
    }));
    const html = render({
      proposedTags: { count: 8, items },
      inReviewTasks: { count: 0, items: [] },
    });
    expect(html).toContain('+3 more');
    expect(html).not.toContain('target-5');
  });

  it('uses the singular noun for one proposed tag', () => {
    const html = render({
      proposedTags: { count: 1, items: [{ id: 't', targetKey: 'k', targetName: 'n', confidence: null }] },
      inReviewTasks: { count: 0, items: [] },
    });
    expect(html).toContain('1 proposed tag · 0 in review');
  });
});
