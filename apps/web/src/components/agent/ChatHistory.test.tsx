import { renderToStaticMarkup } from 'react-dom/server';
import { MemoryRouter } from 'react-router-dom';
import { describe, expect, it } from 'vitest';
import { chatSessionSummarySchema, type ChatSessionSummary } from '@fluid-coding/contracts';
import { ChatHistory } from './ChatHistory';

const session = (id: string, running = false): ChatSessionSummary => chatSessionSummarySchema.parse({
  id, title: `Chat ${id}`, agent: 'claude', taskKey: 'local:1', turnCount: 1, updatedAt: '2026-01-02T00:00:00Z', running,
});

const noop = () => undefined;
const render = (sessions: ChatSessionSummary[], activeId: string | null, activeRunning: boolean) => renderToStaticMarkup(
  <MemoryRouter>
    <ChatHistory sessions={sessions} activeId={activeId} activeRunning={activeRunning}
      onRefresh={noop} onOpen={noop} onRename={noop} onDelete={noop} />
  </MemoryRouter>,
);

describe('ChatHistory', () => {
  it('beams the open conversation while its live turn runs', () => {
    const html = render([session('a'), session('b'), session('c')], 'b', true);
    expect(html.match(/data-running="true"/g)).toHaveLength(1);
    expect(html.match(/data-running="false"/g)).toHaveLength(2);
    expect(html).toMatch(/data-active="true"\s+data-running="true"/);
  });

  it('beams every conversation the list still marks running, selected or not', () => {
    const html = render([session('a', true), session('b'), session('c', true)], 'b', false);
    expect(html.match(/data-running="true"/g)).toHaveLength(2);
    expect(html.match(/data-active="true"\s+data-running="false"/)).not.toBeNull();
    expect(html.match(/data-active="false"\s+data-running="true"/g)).toHaveLength(2);
  });

  it('beams a background run in a list with no selection at all', () => {
    const html = render([session('a'), session('b', true)], null, false);
    expect(html.match(/data-running="true"/g)).toHaveLength(1);
  });

  it('beams nothing once the turn settles', () => {
    expect(render([session('a'), session('b')], 'b', false)).not.toContain('data-running="true"');
  });

  it('lists titles only, with actions behind a hover button', () => {
    const html = render([session('a'), session('b'), session('c')], null, false);
    expect(html).toContain('>Chat a</span>');
    expect(html).not.toContain('turn');
    expect(html).not.toContain('Rename');
    expect(html).toContain('aria-label="Actions for Chat a"');
  });
});

describe('ChatHistory expansion', () => {
  it('starts a live run expanded and a settled one collapsed', () => {
    const live = chatSessionSummarySchema.parse({
      id: 'run', title: 'Live run', agent: 'claude', taskKey: 'local:2', turnCount: 1,
      updatedAt: '2026-01-02T00:00:00Z', running: true, runState: 'running', lastMessageTail: 'writing…',
    });
    const html = render([live, session('done')], null, false);
    expect(html).toContain('aria-label="Collapse Live run"');
    expect(html).toContain('aria-label="Expand Chat done"');
  });
});
