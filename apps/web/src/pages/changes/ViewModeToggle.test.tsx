import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';
import { ViewModeToggle } from './ViewModeToggle';

describe('ViewModeToggle', () => {
  it('is a labelled group with the current mode checked', () => {
    const html = renderToStaticMarkup(<ViewModeToggle mode="tree" onChange={vi.fn()} />);
    expect(html).toContain('aria-label="Changes view mode"');
    expect(html).toMatch(/aria-checked="true"[^>]*>Tree</);
    expect(html).toMatch(/aria-checked="false"[^>]*>List</);
  });
});
