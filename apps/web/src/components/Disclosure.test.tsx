import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { Disclosure } from './Disclosure';

describe('Disclosure', () => {
  it('is a native collapsed details with a Details summary', () => {
    const html = renderToStaticMarkup(<Disclosure><p>body</p></Disclosure>);
    expect(html).toContain('<details');
    expect(html).not.toContain(' open');
    expect(html).toContain('>Details');
  });

  it('puts the summary first, so the browser toggles it on click, Enter and Space', () => {
    // No DOM environment in this package: the native element is the keyboard contract.
    const html = renderToStaticMarkup(<Disclosure label="More" note="hint"><p>body</p></Disclosure>);
    expect(html).toMatch(/^<details[^>]*><summary[^>]*>More<span[^>]*>hint<\/span><\/summary>/);
    expect(html).not.toContain('tabindex');
  });
});
