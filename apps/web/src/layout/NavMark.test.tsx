import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { NavMark, navMarkNames } from './NavMark';

describe('navigation marks', () => {
  it('renders one distinct outlined glyph per destination', () => {
    const markup = navMarkNames.map((name) => renderToStaticMarkup(<NavMark name={name} />));

    expect(markup).toHaveLength(10);
    expect(new Set(markup).size).toBe(markup.length);
    for (const html of markup) {
      expect(html).toContain('<svg');
      expect(html).toMatch(/<(path|rect|circle)\b/);
      expect(html).not.toContain('fill=');
    }
  });
});
