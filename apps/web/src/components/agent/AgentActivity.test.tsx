import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import type { ChatTurn } from '@fluid-coding/contracts';
import { AgentActivity } from './AgentActivity';

const turn = (overrides: Partial<ChatTurn>): ChatTurn => ({
  prompt: 'Record demo videos', agentSession: '', messages: [], patches: [], narrative: null,
  createdAt: '2026-11-27T09:02:40Z', pending: false, ...overrides,
} as ChatTurn);

describe('AgentActivity', () => {
  it('shows a working state for a stored pending turn with no messages', () => {
    const html = renderToStaticMarkup(
      <AgentActivity turns={[turn({ pending: true })]} pendingPrompt={null} agent="opencode" busy />,
    );
    expect(html).toContain('Agent is working');
    expect(html).toContain('agent-working');
  });

  it('shows the answer and no working state once the turn is settled', () => {
    const html = renderToStaticMarkup(
      <AgentActivity turns={[turn({ messages: ['Done.'] })]} pendingPrompt={null} agent="opencode" busy={false} />,
    );
    expect(html).toContain('Done.');
    expect(html).not.toContain('agent-working');
  });
});
