import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { ChatsSection } from './TaskChats';

const chat = (id: string, status: 'running' | 'finished' | 'failed') => ({
  id,
  title: `Chat ${id}`,
  status,
  updatedAt: '2026-11-30T10:00:00Z',
  agent: 'claude',
  turnCount: 1,
});

describe('ChatsSection', () => {
  it('lists each chat with its status', () => {
    const html = renderToStaticMarkup(
      <ChatsSection state={{ status: 'ready', chats: [chat('a', 'running'), chat('b', 'failed')] }} />,
    );
    expect(html).toContain('Chat a');
    expect(html).toContain('Running');
    expect(html).toContain('Failed');
  });

  it('shows an empty state when no chat is linked', () => {
    const html = renderToStaticMarkup(<ChatsSection state={{ status: 'ready', chats: [] }} />);
    expect(html).toContain('No chat has worked on this issue yet.');
  });

  it('reports a read error', () => {
    const html = renderToStaticMarkup(<ChatsSection state={{ status: 'error', message: 'down' }} />);
    expect(html).toContain('Chats unavailable: down');
  });
});
