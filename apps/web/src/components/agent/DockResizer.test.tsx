import { renderToStaticMarkup } from 'react-dom/server';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { DockResizer } from './DockResizer';

const noop = () => undefined;

function renderResizer(width: number) {
  return renderToStaticMarkup(
    <DockResizer width={width} onResize={noop} onCommit={noop} onReset={noop} />,
  );
}

describe('DockResizer', () => {
  beforeEach(() => {
    vi.stubGlobal('window', {
      innerWidth: 1280,
      addEventListener: () => undefined,
      removeEventListener: () => undefined,
    });
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('exposes the divider bounds and current width for the viewport', () => {
    const html = renderResizer(410);
    expect(html).toContain('role="separator"');
    expect(html).toContain('aria-valuemin="320"');
    expect(html).toContain('aria-valuemax="684"');
    expect(html).toContain('aria-valuenow="410"');
    expect(html).toContain('tabindex="0"');
  });

  it('lowers the maximum on a narrower window', () => {
    vi.stubGlobal('window', {
      innerWidth: 1000,
      addEventListener: () => undefined,
      removeEventListener: () => undefined,
    });
    expect(renderResizer(410)).toContain('aria-valuemax="404"');
  });

  it('keeps the minimum as the maximum on very narrow windows', () => {
    vi.stubGlobal('window', {
      innerWidth: 600,
      addEventListener: () => undefined,
      removeEventListener: () => undefined,
    });
    expect(renderResizer(410)).toContain('aria-valuemax="320"');
  });
});
