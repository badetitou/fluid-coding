import { describe, expect, it } from 'vitest';
import { renderToStaticMarkup } from 'react-dom/server';
import { DockHeader } from './DockHeader';

const noop = () => undefined;
const base = {
  configured: true, label: 'Codex', status: 'Ready', onNewConversation: noop, onToggleSheet: noop, onClose: noop,
};

describe('DockHeader', () => {
  it('labels its icon-only buttons', () => {
    const markup = renderToStaticMarkup(<DockHeader {...base} sheetFull={false} />);
    expect(markup).toContain('aria-label="New conversation"');
    expect(markup).toContain('aria-label="Expand the agent"');
    expect(markup).toContain('aria-label="Close agent dock"');
  });

  it('uses the collapse label when the sheet is expanded', () => {
    const markup = renderToStaticMarkup(<DockHeader {...base} sheetFull />);
    expect(markup).toContain('aria-label="Show the page behind the agent"');
    expect(markup).toContain('aria-pressed="true"');
  });
});
