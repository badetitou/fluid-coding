import { renderToStaticMarkup } from 'react-dom/server';
import { MemoryRouter, Route, Routes } from 'react-router-dom';
import { describe, expect, it } from 'vitest';
import { AiReviewPage } from './AiReviewPage';

describe('AiReviewPage', () => {
  it('draws the AI views in the same tab bar the review page uses', () => {
    const html = renderToStaticMarkup(
      <MemoryRouter initialEntries={['/ai-review/session-analysis']}>
        <Routes>
          <Route path="ai-review" element={<AiReviewPage />}>
            <Route path=":view" element={<p>view body</p>} />
          </Route>
        </Routes>
      </MemoryRouter>,
    );
    expect(html).toContain('aria-label="AI views"');
    expect(html).toContain('Session analysis');
    expect(html).toContain('view body');
    expect(html).toMatch(/href="[^"]*\/session-analysis"/);
  });
});
