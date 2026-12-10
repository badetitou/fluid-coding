import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { PairButton } from './PairButton';

describe('PairButton', () => {
  it('is disabled without a server', () => {
    expect(renderToStaticMarkup(<PairButton mode="mock" />)).toContain('disabled=""');
  });
  it('is enabled with a server', () => {
    const html = renderToStaticMarkup(<PairButton mode="server" />);
    expect(html).not.toContain('disabled=""');
    expect(html).toContain('Pair other device');
  });
});
