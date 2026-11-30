import { createRef } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { DockToggle } from './DockToggle';

describe('DockToggle', () => {
  it('renders a labelled icon-only button for the open panel', () => {
    const html = renderToStaticMarkup(<DockToggle open onToggle={() => undefined} />);
    expect(html).toContain('aria-label="Hide the AI chat panel"');
    expect(html).toContain('aria-pressed="true"');
    expect(html).toContain('aria-controls="agent-dock"');
    expect(html).toContain('class="icon-btn dock-toggle is-open"');
    expect(html).toContain('<svg');
    expect(html).not.toContain('AI Chat<');
  });

  it('announces the closed state for a hidden panel', () => {
    const html = renderToStaticMarkup(<DockToggle open={false} onToggle={() => undefined} />);
    expect(html).toContain('aria-label="Show the AI chat panel"');
    expect(html).toContain('aria-pressed="false"');
    expect(html).toContain('class="icon-btn dock-toggle"');
  });

  it('keeps the same label when a button ref is attached', () => {
    const html = renderToStaticMarkup(
      <DockToggle open={false} onToggle={() => undefined} buttonRef={createRef<HTMLButtonElement>()} />,
    );
    expect(html).toContain('aria-label="Show the AI chat panel"');
  });
});
