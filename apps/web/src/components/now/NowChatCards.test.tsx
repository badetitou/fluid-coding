import type { ButtonHTMLAttributes, MouseEvent, ReactElement } from 'react';
import { describe, expect, it, vi } from 'vitest';
import { renderToStaticMarkup } from 'react-dom/server';
import type { NowChatCard } from '@fluid-coding/contracts';
import { NowChatCardItem } from './NowChatCard';
import { NowChatCards } from './NowChatCards';

const card = (id: string, status: NowChatCard['status']): NowChatCard => ({
  id,
  title: `Chat ${id}`,
  summary: `Summary of ${id}.`,
  status,
  taskKey: 'local:task-1',
  agent: 'claude',
  updatedAt: '2026-11-30T10:00:00Z',
  parkedAt: '2026-11-30T10:01:00Z',
});

const noop = (): void => undefined;

describe('NowChatCards', () => {
  it('renders nothing without a card and without an error', () => {
    expect(renderToStaticMarkup(<NowChatCards cards={[]} error={null} onOpen={noop} onArchive={noop} />)).toBe('');
  });

  it('renders one card per parked chat, with its summary and a beam only while running', () => {
    const html = renderToStaticMarkup(
      <NowChatCards cards={[card('a', 'running'), card('b', 'finished')]} error={null} onOpen={noop} onArchive={noop} />,
    );
    expect(html).toContain('2 chats on Now');
    expect(html).toContain('Summary of a.');
    expect(html).toContain('Summary of b.');
    expect(html.match(/data-running="true"/g)).toHaveLength(1);
    expect(html.match(/data-running="false"/g)).toHaveLength(1);
    expect(html).toContain('aria-label="Archive card: Chat a"');
  });

  it('reports a read error even without cards', () => {
    const html = renderToStaticMarkup(<NowChatCards cards={[]} error="down" onOpen={noop} onArchive={noop} />);
    expect(html).toContain('Chats on Now: down');
  });

  it('wires the open and archive actions to the card id', () => {
    const onArchive = vi.fn();
    const onOpen = vi.fn();
    const item = NowChatCardItem({ card: card('a', 'running'), onOpen, onArchive }) as ReactElement<{
      children: ReactElement<{ children: ReactElement<ButtonHTMLAttributes<HTMLButtonElement>>[] }>;
    }>;
    const [open, archive] = item.props.children.props.children;
    open?.props.onClick?.({} as MouseEvent<HTMLButtonElement>);
    archive?.props.onClick?.({} as MouseEvent<HTMLButtonElement>);
    expect(onOpen).toHaveBeenCalledWith('a');
    expect(onArchive).toHaveBeenCalledWith('a');
  });
});
