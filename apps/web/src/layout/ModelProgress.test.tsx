import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { ModelProgress } from './ModelProgress';

describe('ModelProgress', () => {
  it('announces the processing model with a spinning ring', () => {
    const html = renderToStaticMarkup(<ModelProgress />);

    expect(html).toContain('role="status"');
    expect(html).toContain('aria-label="Model is processing a version"');
    expect(html).toContain('motion-safe:animate-spin');
  });
});
