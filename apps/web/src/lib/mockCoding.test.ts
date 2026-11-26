import { describe, expect, it } from 'vitest';
import {
  agentRequestSchema,
  agentResponseSchema,
  languageQuerySchema,
  narrativeRequestSchema,
  narrativeResponseSchema,
  patchProposalSchema,
} from '@fluid-coding/contracts';
import {
  mockAgentPlugins,
  mockAgentResponse,
  mockApplyEdit,
  mockLanguageQuery,
  mockNarrative,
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
    expect(mockApplyEdit('edit-1', 'edit').files.length).toBeGreaterThan(0);
    expect(() => mockApplyEdit('edit-1', 'propose')).toThrow(/propose/);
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

describe('mock language and narrative fallbacks', () => {
  it('returns a validated static-provider query', () => {
    const query = languageQuerySchema.parse({
      path: 'src/a.ts',
      source: 'export function alpha() { return 1; }',
    });
    const result = mockLanguageQuery(query);
    expect(result.providerId).toBe('typescript-static');
    expect(result.symbols.map((symbol) => symbol.name)).toContain('alpha');
  });

  it('labels narrative as deterministic enrichment', () => {
    const response = mockNarrative(
      narrativeRequestSchema.parse({ facts: { task: 'local:12', files: 2 }, tone: 'concise' }),
    );
    expect(() => narrativeResponseSchema.parse(response)).not.toThrow();
    expect(response.deterministic).toBe(true);
    expect(response.text).toContain('enrichment');
  });
});
