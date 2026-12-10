import { describe, expect, it } from 'vitest';
import { renderToStaticMarkup } from 'react-dom/server';
import { Icon } from './Icon';
import { iconNames } from './icons';

describe('Icon', () => {
  it('ships a usable icon set', () => {
    expect(iconNames.length).toBeGreaterThanOrEqual(20);
  });

  it.each(iconNames)('renders %s as a decorative 24x24 svg', (name) => {
    const markup = renderToStaticMarkup(<Icon name={name} />);
    expect(markup).toContain('aria-hidden="true"');
    expect(markup).toContain('viewBox="0 0 24 24"');
    expect(markup).toContain(`data-icon="${name}"`);
    expect(markup).toMatch(/<(path|circle|line|rect|polyline)\b/);
  });

  it('defaults to 16px and honours a custom size', () => {
    expect(renderToStaticMarkup(<Icon name="close" />)).toContain('width="16" height="16"');
    expect(renderToStaticMarkup(<Icon name="close" size={24} />)).toContain('width="24"');
  });

  it('draws grip and more as dots only', () => {
    expect(renderToStaticMarkup(<Icon name="grip" />)).toContain('icon-dots');
    expect(renderToStaticMarkup(<Icon name="more" />)).toContain('icon-dots');
    expect(renderToStaticMarkup(<Icon name="close" />)).not.toContain('icon-dots');
  });
});
