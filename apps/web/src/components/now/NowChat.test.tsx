import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import type { ChatTurn } from '@fluid-coding/contracts';
import type { TaskComposerController } from '../../pages/now/useTaskComposer';
import { prefersReducedMotion } from '../../pages/now/chatMode';
import { NowChat } from './NowChat';

const controller = { messages: [{ role: 'user', content: 'hi' }], phase: 'idle', draft: null, set: [] } as unknown as TaskComposerController;

const runningTurn = {
  prompt: 'Add CSV export',
  agentSession: '',
  messages: ['Reading the brief', 'Checking the Board'],
  patches: [],
  narrative: null,
  createdAt: '2026-11-27T10:00:00Z',
  pending: true,
  tools: [{
    id: 'read-1', name: 'Bash', summary: 'cargo test -p fluid-core', status: 'running',
    output: null, position: 1,
  }],
} as unknown as ChatTurn;

describe('NowChat without matchMedia', () => {
  it('renders and reports no reduced-motion preference', () => {
    expect(typeof window === 'undefined' || typeof window.matchMedia !== 'function').toBe(true);
    expect(prefersReducedMotion()).toBe(false);
    expect(renderToStaticMarkup(<NowChat controller={controller} agentLabel="Fluid Agent" />)).toContain('aria-live');
  });

  it('renders the in-flight turn with the dock activity, tools and streaming text', () => {
    const asking = {
      ...controller,
      phase: 'asking',
      sent: 'Add CSV export',
      conversationId: 'chat-intake-1',
      progress: [runningTurn],
    } as unknown as TaskComposerController;
    const html = renderToStaticMarkup(<NowChat controller={asking} agentLabel="Fluid Agent" />);
    expect(html).toContain('Checking the Board');
    expect(html).toContain('cargo test -p fluid-core');
    expect(html).toContain('tool-calls');
    expect(html).toContain('Agent is working');
    expect(html).not.toContain('now-typing');
    // The latest user turn belongs to the live run, so it appears once.
    expect(html.match(/Add CSV export/g)).toHaveLength(1);
  });
});
