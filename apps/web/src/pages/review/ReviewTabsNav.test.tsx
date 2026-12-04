import { renderToStaticMarkup } from 'react-dom/server';
import { MemoryRouter } from 'react-router-dom';
import { describe, expect, it } from 'vitest';
import { mockReviewTabs } from '../../mock/reviewTabs';
import { ReviewTabsNav } from './ReviewTabsNav';

function render(props: Parameters<typeof ReviewTabsNav>[0]): string {
  return renderToStaticMarkup(
    <MemoryRouter initialEntries={['/review/changes']}>
      <ReviewTabsNav {...props} />
    </MemoryRouter>,
  );
}

describe('ReviewTabsNav', () => {
  it('renders one tab per catalog entry, a project plugin included', () => {
    const plugin = { ...mockReviewTabs.tabs[1]!, id: 'core-structure', title: 'Core structure', source: 'installed' as const };
    const html = render({ catalog: { tabs: [...mockReviewTabs.tabs, plugin], errors: [] }, error: null });
    for (const title of ['Changes', 'Session analysis', 'Core structure'])
      expect(html).toContain(title);
    // Links are relative to the review route: the tab id is the URL segment.
    expect(html).toMatch(/href="[^"]*\/core-structure"/);
    expect(html).not.toContain('data-bound="false"');
  });

  it('keeps an unbound view in the bar, dimmed, with its reason', () => {
    const tab = {
      id: 'nope-view',
      title: 'Nope',
      version: '1.0.0',
      source: 'installed' as const,
      bound: false,
      unboundReason: 'analysis `nope` is not registered',
    };
    const html = render({ catalog: { tabs: [...mockReviewTabs.tabs, tab], errors: [] }, error: null });
    expect(html).toContain('data-bound="false"');
    expect(html).toContain('title="analysis `nope` is not registered"');
  });

  it('lists refused plugins by manifest path and shows a load failure', () => {
    const errors = [{ path: '.fluid/plugins/x/plugin.json', code: 'invalidJson' as const, message: 'expected value' }];
    expect(render({ catalog: { tabs: [], errors }, error: null })).toContain('.fluid/plugins/x/plugin.json: expected value');
    expect(render({ catalog: null, error: 'offline' })).toContain('Review tabs could not load: offline');
  });
});
