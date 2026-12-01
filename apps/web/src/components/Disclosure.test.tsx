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
});
