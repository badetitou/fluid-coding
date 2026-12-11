import { renderToStaticMarkup } from 'react-dom/server';
import type { ChatSessionSummary } from '@fluid-coding/contracts';
import { describe, expect, it, vi } from 'vitest';
import { ChatHistoryPanelView } from './ChatHistoryPanelView';

const summary = (id: string, running: boolean): ChatSessionSummary => ({
  id,
  title: `Conversation ${id}`,
  updatedAt: '2026-12-01T10:00:00Z',
  taskKey: 'local:155',
  agent: 'fluid',
  turnCount: 2,
  running,
  runState: running ? 'running' : 'idle',
  lastMessageTail: '',
  lastRunTools: { total: 0, searches: 0, edits: 0 }, lastRunSteps: [],
});

const render = (conversations: ChatSessionSummary[]): string =>
  renderToStaticMarkup(
    <ChatHistoryPanelView
      conversations={conversations}
      loading={false}
      error={null}
      onDelete={() => undefined}
      onClear={() => undefined}
    />,
  );

describe('ChatHistoryPanelView', () => {
  it('beams every running conversation, not only the first one found', () => {
    const html = render([summary('finished', false), summary('running', true), summary('also-running', true)]);
    expect(html.match(/data-running="true"/g)).toHaveLength(2);
    expect(html.match(/data-running="true"/g)).toHaveLength(2);
    expect(html.match(/<li /g)).toHaveLength(3);
  });

  it('leaves finished conversations with their plain style', () => {
    const html = render([summary('a', false), summary('b', false)]);
    expect(html).not.toContain('data-running=');
    expect(html).not.toContain('chat-beam');
    expect(html.match(/<li /g)).toHaveLength(2);
  });

  it('stays a management screen: Delete and Clear all, no Open action', () => {
    const onDelete = vi.fn();
    const onClear = vi.fn();
    const html = renderToStaticMarkup(
      <ChatHistoryPanelView
        conversations={[summary('a', true)]}
        loading={false}
        error={null}
        onDelete={onDelete}
        onClear={onClear}
      />,
    );
    expect(html).toContain('Clear all');
    expect(html).toContain('aria-label="Delete conversation Conversation a"');
    expect(html).not.toMatch(/>\s*Open\b/);
    expect(html).not.toContain('history-open');
    expect(html).not.toContain('conversation-handoff');
  });
});
