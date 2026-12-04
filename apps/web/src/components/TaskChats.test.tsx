import type { ButtonHTMLAttributes, MouseEvent, ReactElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';
import { ChatRow, ChatsSection } from './TaskChats';

const chat = (id: string, status: 'running' | 'finished' | 'failed') => ({
  id,
  title: `Chat ${id}`,
  status,
  updatedAt: '2026-11-30T10:00:00Z',
  agent: 'claude',
  turnCount: 1,
});

const noop = (): void => undefined;

describe('ChatsSection', () => {
  it('lists each chat as an accessible button with its status', () => {
    const html = renderToStaticMarkup(
      <ChatsSection state={{ status: 'ready', chats: [chat('a', 'running'), chat('b', 'failed')] }}
        onOpen={noop} />,
    );
    expect(html).toContain('aria-label="Open chat: Chat a"');
    expect(html).toContain('aria-label="Open chat: Chat b"');
    expect(html).toContain('Chat a');
    expect(html).toContain('Running');
    expect(html).toContain('Failed');
  });

  it('emits the chat id when the button is clicked', () => {
    const onOpen = vi.fn();
    const row = ChatRow({ chat: chat('a', 'running'), onOpen });
    const open = row.props.children as ReactElement<ButtonHTMLAttributes<HTMLButtonElement>>;
    open?.props.onClick?.({} as MouseEvent<HTMLButtonElement>);
    expect(onOpen).toHaveBeenCalledTimes(1);
    expect(onOpen).toHaveBeenCalledWith('a');
  });

  it('shows an empty state when no chat is linked', () => {
    const html = renderToStaticMarkup(
      <ChatsSection state={{ status: 'ready', chats: [] }} onOpen={noop} />,
    );
    expect(html).toContain('No chat has worked on this issue yet.');
  });

  it('reports a read error', () => {
    const html = renderToStaticMarkup(
      <ChatsSection state={{ status: 'error', message: 'down' }} onOpen={noop} />,
    );
    expect(html).toContain('Chats unavailable: down');
  });
});
