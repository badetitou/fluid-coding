import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { Breadcrumbs } from './Breadcrumbs';

describe('Breadcrumbs', () => {
  it('links every level but the current one, which is marked as the step', () => {
    const html = renderToStaticMarkup(<Breadcrumbs crumbs={['claude', 'Find it']} onNavigate={() => undefined} />);
    expect(html).toContain('<button type="button">claude</button>');
    expect(html).toContain('<span>Find it</span>');
    expect(html).toContain('aria-current="step"');
  });
});
