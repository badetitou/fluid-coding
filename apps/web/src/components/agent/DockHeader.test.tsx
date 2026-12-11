import { describe, expect, it } from 'vitest';
import { renderToStaticMarkup } from 'react-dom/server';
import { DockHeader } from './DockHeader';

const noop = () => undefined;
const base = {
  configured: true, label: 'Codex', status: 'Ready', onNewConversation: noop,
};

describe('DockHeader', () => {
  it('labels its new conversation button', () => {
    const markup = renderToStaticMarkup(<DockHeader {...base} />);
    expect(markup).toContain('aria-label="New conversation"');
  });

  it('shows only the new conversation button', () => {
    const markup = renderToStaticMarkup(<DockHeader {...base} />);
    expect(markup.match(/<button/g)).toHaveLength(1);
  });
});
