import { renderToStaticMarkup } from 'react-dom/server';
import { MemoryRouter } from 'react-router-dom';
import { describe, expect, it } from 'vitest';
import { mockGeneralView } from '../../lib/settingsMock';
import { ChatField, type ChatFieldActions, type ChatFieldControls, type ChatFieldView } from './ChatField';

const view: ChatFieldView = {
  value: 'next task', label: 'Describe a task for this project', placeholder: 'Describe a task…',
  canSend: true,
};
const actions: ChatFieldActions = {
  onChange: () => undefined, onSubmit: () => undefined, onKeyDown: () => undefined,
  onTrust: () => undefined, onProvider: () => undefined, onModel: () => undefined,
};
const controls: ChatFieldControls = {
  trust: 'propose', settings: mockGeneralView(),
  files: ['apps/web/src/App.tsx', 'apps/web/src/pages/NowPage.tsx', 'crates/fluid-server/src/main.rs'],
  command: 'claude -p --output-format json',
};

function render(overrides: Partial<ChatFieldView> = {}) {
  return renderToStaticMarkup(
    <MemoryRouter>
      <ChatField view={{ ...view, ...overrides }} actions={actions} controls={controls}
        details={<span>Intake note</span>} />
    </MemoryRouter>,
  );
}

describe('ChatField', () => {
  it('renders the dock field for both chats: prompt line, selects, context, gear and send', () => {
    const markup = render();
    expect(markup).toContain('class="composer-input"');
    expect(markup).toContain('composer-prompt-mark');
    expect(markup).toContain('aria-label="Describe a task for this project"');
    for (const label of ['Agent mode', 'LLM provider', 'Model', 'Workspace context', 'Task and agent settings']) {
      expect(markup).toContain(`aria-label="${label}"`);
    }
    expect(markup).toContain('aria-label="Send message"');
    expect(markup).not.toContain('composer-chip-status');
    expect(markup).not.toContain('composer-details');
    expect(markup).not.toContain('<details');
  });

  it('can keep the intake-only chips visible but disabled', () => {
    const markup = render({ trustDisabled: true, contextDisabled: true });
    expect(markup).toMatch(/aria-label="Agent mode"[^>]*disabled/);
    expect(markup).toMatch(/aria-label="Workspace context"[^>]*disabled/);
    expect(markup).toContain('aria-label="LLM provider"');
  });
});
