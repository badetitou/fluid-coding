import { describe, expect, it } from 'vitest';
import { agentRequestSchema } from '@fluid-coding/contracts';
import {
  agentWorkbenchReducer,
  errorMessage,
  initialAgentWorkbenchState,
  patchesFromResponse,
  runTaskKey,
} from './agentWorkbench';
import { mockAgentResponse } from './mockCoding';
import { mockNow } from '../mock/now';
import { mockGeneralView } from './settingsMock';

const response = mockAgentResponse(
  agentRequestSchema.parse({ taskKey: 'local:12', prompt: 'fix the parser' }),
);

describe('runTaskKey', () => {
  it('runs on the current task', () => {
    expect(runTaskKey(mockNow)).toBe('local:12');
    expect(runTaskKey({ currentTask: { ...mockNow.currentTask!, key: 'github:x/y#7' } })).toBe('github:x/y#7');
  });

  it('falls back to chat when no task is active', () => {
    expect(runTaskKey({ currentTask: null })).toBe('chat');
    expect(runTaskKey(null)).toBe('chat');
  });
});

describe('agentWorkbenchReducer', () => {
  it('stores an agent run and tracks applied patches', () => {
    const running = agentWorkbenchReducer(initialAgentWorkbenchState, {
      type: 'run',
      value: response,
    });
    expect(running.response?.agent).toBe('fluid');
    expect(running.applied).toEqual([]);

    const patch = patchesFromResponse(running.response)[0];
    if (!patch) throw new Error('test response must include a patch');
    const applied = agentWorkbenchReducer(running, { type: 'applied', value: patch.id });
    expect(applied.applied).toEqual([patch.id]);
    expect(
      agentWorkbenchReducer(applied, { type: 'applied', value: patch.id }).applied,
    ).toHaveLength(1);
  });

  it('clears narrative when a new run arrives', () => {
    const withNarrative = agentWorkbenchReducer(initialAgentWorkbenchState, {
      type: 'narrative',
      value: { text: 'extra', provider: 'deterministic', model: 'local', deterministic: true },
    });
    const rerun = agentWorkbenchReducer(withNarrative, { type: 'run', value: response });
    expect(rerun.narrative).toBeNull();
  });

  it('normalizes errors', () => {
    expect(errorMessage(new Error('boom'))).toBe('boom');
    expect(errorMessage('plain')).toBe('plain');
  });

  it('reopens a persisted conversation at its latest turn', () => {
    const loaded = agentWorkbenchReducer(initialAgentWorkbenchState, { type: 'loadSession', value: {
      id: 'chat-1', title: 'Parser', createdAt: '2026-01-01', updatedAt: '2026-01-02',
      taskKey: 'local:12', agent: 'fluid', trust: 'task', turns: [{ prompt: 'Follow up',
        agentSession: 'agent-2', messages: ['done'], patches: response.patches,
        narrative: null, createdAt: '2026-01-02', pending: false, tools: [], attachments: [] }],
    } });
    expect(loaded.activeConversationId).toBe('chat-1');
    expect(loaded.submittedPrompt).toBe('Follow up');
    expect(loaded.response?.session).toBe('agent-2');
  });

  it('keeps the draft in the input when a conversation reloads while its run is pending', () => {
    const drafting = { ...initialAgentWorkbenchState, prompt: 'next question' };
    const reloaded = agentWorkbenchReducer(drafting, { type: 'loadSession', value: {
      id: 'chat-3', title: 'Run', createdAt: '2026-01-01', updatedAt: '2026-01-02',
      taskKey: 'local:12', agent: 'fluid', trust: 'auto', turns: [{ prompt: 'Start work: fix',
        agentSession: 'agent-3', messages: [], patches: [], narrative: null,
        createdAt: '2026-01-02', pending: true, tools: [], attachments: [] }],
    } });
    expect(reloaded.prompt).toBe('next question');
    expect(reloaded.submittedPrompt).toBe('Start work: fix');
  });

  it('keeps the viewer mode when reopening a conversation recorded in another mode', () => {
    const loaded = agentWorkbenchReducer({ ...initialAgentWorkbenchState, trust: 'auto' }, { type: 'loadSession', value: {
      id: 'chat-2', title: 'Old', createdAt: '2026-01-01', updatedAt: '2026-01-02',
      taskKey: 'local:12', agent: 'fluid', trust: 'task', turns: [],
    } });
    expect(loaded.trust).toBe('auto');
  });

  it('keeps the chosen mode when a new conversation starts', () => {
    const reset = agentWorkbenchReducer({ ...initialAgentWorkbenchState, trust: 'ask' }, { type: 'reset' });
    expect(reset.trust).toBe('ask');
  });

  it('starts at the trust of Create a task, the dock opening mode, so nothing applies before a mode is set', () => {
    expect(initialAgentWorkbenchState.trust).toBe('task');
  });

  it('starts a clean conversation without losing settings or checkpoints', () => {
    const settings = mockGeneralView();
    const configured = {
      ...initialAgentWorkbenchState,
      settings,
      checkpoints: [{ id: 'cp-1', label: 'before edit', createdAt: '2026-01-01', files: ['a.ts'], fileRepos: {} }],
      submittedPrompt: 'old request',
    };
    const reset = agentWorkbenchReducer(configured, { type: 'reset' });
    expect(reset.submittedPrompt).toBeNull();
    expect(reset.settings).toEqual(settings);
    expect(reset.checkpoints).toEqual(configured.checkpoints);
  });
});

describe('agent chat input after a send', () => {
  const typed = agentWorkbenchReducer(initialAgentWorkbenchState, { type: 'prompt', value: 'fix the parser' });
  const sending = agentWorkbenchReducer(typed, {
    type: 'submit',
    value: { prompt: 'fix the parser', conversationId: 'chat-1' },
  });

  it('keeps the text while sending and clears it once the server accepted it', () => {
    expect(sending.prompt).toBe('fix the parser');
    expect(agentWorkbenchReducer(sending, { type: 'sent', value: 'fix the parser' }).prompt).toBe('');
  });

  it('keeps the text when the send fails', () => {
    const failed = agentWorkbenchReducer(sending, { type: 'error', value: 'no provider' });
    expect(failed.prompt).toBe('fix the parser');
    expect(failed.error).toBe('no provider');
  });

  it('keeps text typed while the send was in progress', () => {
    const typing = agentWorkbenchReducer(sending, { type: 'prompt', value: 'and the lexer' });
    expect(agentWorkbenchReducer(typing, { type: 'sent', value: 'fix the parser' }).prompt).toBe('and the lexer');
  });
});
