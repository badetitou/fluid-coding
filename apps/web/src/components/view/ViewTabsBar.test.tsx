import { renderToStaticMarkup } from 'react-dom/server';
import { MemoryRouter, Route, Routes } from 'react-router-dom';
import { describe, expect, it } from 'vitest';
import { ViewTabsBar } from './ViewTabsBar';

describe('ViewTabsBar', () => {
  it('keeps the query string when it switches tabs, so the selected sessions stay', () => {
    // The bar sits in the page's layout route, so its relative links resolve under that route.
    const html = renderToStaticMarkup(
      <MemoryRouter initialEntries={['/ai-review/session-analysis?ids=chat-1']}>
        <Routes>
          <Route
            path="ai-review"
            element={<ViewTabsBar label="AI views" items={[{ id: 'session-analysis', title: 'Session analysis' }, { id: 'activity', title: 'Activity' }]} />}
          >
            <Route path=":view" element={null} />
          </Route>
        </Routes>
      </MemoryRouter>,
    );
    expect(html).toMatch(/href="\/ai-review\/activity\?ids=chat-1"/);
  });
});
