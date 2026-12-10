import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { Disclosure } from './Disclosure';

describe('Disclosure', () => {
  it('is a collapsed button trigger with a Details label, and keeps the body out of the page', () => {
    const html = renderToStaticMarkup(<Disclosure><p>body</p></Disclosure>);
    expect(html).toContain('<button');
    expect(html).toContain('aria-expanded="false"');
    expect(html).toContain('Details');
    expect(html).not.toContain('body');
  });

  it('puts the trigger first, with the note after the label, so Enter and Space toggle it', () => {
    // No DOM environment in this package: a native button is the keyboard contract.
    const html = renderToStaticMarkup(<Disclosure label="More" note="hint"><p>body</p></Disclosure>);
    expect(html).toMatch(/<button[^>]*><span>More<\/span><span[^>]*>hint<\/span>/);
    expect(html).not.toContain('tabindex');
  });
});
