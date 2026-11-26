import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { NowErrorBanner } from './NowErrorBanner';

describe('NowErrorBanner', () => {
  it('names the failed request, shows the reason and a retry button', () => {
    const html = renderToStaticMarkup(
      <NowErrorBanner message="HTTP 500" onRetry={() => undefined} />,
    );
    expect(html).toContain('role="alert"');
    expect(html).toContain('Could not load /api/now');
    expect(html).toContain('HTTP 500');
    expect(html).toContain('>Retry<');
  });
});
