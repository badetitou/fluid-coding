import { describe, expect, it } from 'vitest';
import {
  agentRequestSchema,
  agentResponseSchema,
  patchProposalSchema,
} from '@fluid-coding/contracts';
import {
  mockAgentPlugins,
  mockAgentResponse,
  mockApplyEdit,
  mockRecordChatSession,
  mockGetChatSession,
  mockRenameChatSession,
  mockDeleteChatSession,
} from './mockCoding';
import { mockEditorFiles } from '../mock/editorFiles';

const request = agentRequestSchema.parse({ taskKey: 'local:12', prompt: 'fix the parser' });

describe('mockAgentResponse', () => {
  it('is deterministic and validates against the agent and patch schemas', () => {
    const response = mockAgentResponse(request);
    expect(response).toEqual(mockAgentResponse(request));
    expect(() => agentResponseSchema.parse(response)).not.toThrow();

    const patch = response.patches[0];
    if (!patch) throw new Error('a deterministic patch is expected');
    expect(() => patchProposalSchema.parse(patch)).not.toThrow();
    expect(patch.taskKey).toBe('local:12');
    expect(patch.files[0]?.path).toBe(mockEditorFiles[0]?.path);
    expect(patch.files[0]?.hunks[0]?.newLines[0]).toContain('fix the parser');
  });

  it('lists the real agent plugin ids and enforces apply trust', () => {
    expect(mockAgentPlugins().map((plugin) => plugin.id)).toEqual(['fluid', 'opencode', 'claude-code']);
    expect(mockApplyEdit('edit-1', 'ask').files.length).toBeGreaterThan(0);
    expect(() => mockApplyEdit('edit-1', 'task')).toThrow(/task/);
  });
});

describe('mock chat history', () => {
  it('appends, renames, reopens and deletes a conversation', () => {
    const first = agentRequestSchema.parse({ ...request, conversationId: 'chat-test', prompt: 'First' });
    const second = agentRequestSchema.parse({ ...request, conversationId: 'chat-test', prompt: 'Second' });
    mockRecordChatSession('fake', first, mockAgentResponse(first));
    mockRecordChatSession('fake', second, mockAgentResponse(second));
    expect(mockGetChatSession('chat-test').turns).toHaveLength(2);
    expect(mockRenameChatSession('chat-test', 'Parser work').title).toBe('Parser work');
    expect(mockDeleteChatSession('chat-test')).toBe('chat-test');
    expect(() => mockGetChatSession('chat-test')).toThrow(/not found/);
  });
});
