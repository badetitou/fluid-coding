import {
  agentPluginsSchema,
  agentRequestSchema,
  agentResponseSchema,
  agentRunStopSchema,
  attachmentRefSchema,
  pickAttachmentResponseSchema,
  type AttachmentRef,
  answerQuestionResponseSchema,
  type AgentRunStop,
  type LayoutDirection,
  applyEditRequestSchema,
  applyEditResultSchema,
  checkpointListSchema,
  chatSessionListSchema,
  chatSessionSchema,
  clearAgentSessionsResultSchema,
  deleteAgentSessionResultSchema,
  clearChatSessionsResultSchema,
  deleteChatSessionResultSchema,
  languageProviderManifestsSchema,
  languageQueryResultSchema,
  languageQuerySchema,
  narrativePluginsSchema,
  narrativeRequestSchema,
  narrativeResponseSchema,
  restoreCheckpointResultSchema,
  renameChatSessionSchema,
  sessionGraphSchema,
  type AgentRequest,
  type AgentResponse,
  type AnswerQuestionResponse,
  type QuestionAnswer,
  type AgentStartResponse,
  agentStartResponseSchema,
  type AgentTrustMode,
  type ApplyEditResult,
  type CheckpointList,
  type ChatSession,
  type ChatSessionSummary,
  type LanguageProviderManifests,
  type LanguageQuery,
  type LanguageQueryResult,
  type NarrativeRequest,
  type NarrativeResponse,
  type PluginManifest,
  type RestoreCheckpointResult,
  type SessionGraph,
  type ToolDescriptor,
  toolCatalogSchema,
} from '@fluid-coding/contracts';
import { apiMode, deleteJson, getJson, sendJson } from './client';
import {
  mockAgentPlugins,
  mockAgentResponse,
  mockApplyEdit,
  mockCheckpoints,
  mockLanguageProviders,
  mockLanguageQuery,
  mockNarrative,
  mockNarrativePlugins,
  mockRestoreCheckpoint,
  mockChatSessions,
  mockDeleteChatSession,
  mockGetChatSession,
  mockRecordChatSession,
  mockRenameChatSession,
} from '../lib/mockCoding';

const segment = (value: string): string => encodeURIComponent(value);

/** One request for the whole selection; the server builds the graph and owns expansion. */
export function fetchSessionAnalysis(
  ids: string[],
  expand: string[],
  direction: LayoutDirection = 'down',
): Promise<SessionGraph> {
  const params = new URLSearchParams();
  if (ids.length) params.set('ids', ids.slice(0, 20).join(','));
  if (expand.length) params.set('expand', expand.slice(0, 20).join(','));
  if (direction !== 'down') params.set('direction', direction);
  if (apiMode === 'mock') {
    return Promise.resolve(
      sessionGraphSchema.parse({
        sessions: ids.map((id) => ({
          id,
          title: id,
          agent: '',
          provider: '',
          conversationId: null,
          startMs: 0,
          endMs: 0,
        })),
        nodes: [],
        edges: [],
        stats: { nodeCount: 0, edgeCount: 0, toolCallCount: 0, totalDurationMs: 0, droppedNodes: 0 },
        direction,
      }),
    );
  }
  return getJson<unknown>(`/session-analysis?${params.toString()}`).then((value) =>
    sessionGraphSchema.parse(value),
  );
}

/** Validated seam for the chat-editing, language-provider and narrative routes. */
export const codingApi = {
  agentPlugins(): Promise<PluginManifest[]> {
    if (apiMode === 'mock') return Promise.resolve(mockAgentPlugins());
    return getJson<unknown>('/agents/plugins').then((value) => agentPluginsSchema.parse(value));
  },

  runAgent(id: string, request: AgentRequest): Promise<AgentResponse> {
    const body = agentRequestSchema.parse(request);
    if (apiMode === 'mock') {
      const response = mockAgentResponse(body);
      mockRecordChatSession(id, body, response);
      return Promise.resolve(response);
    }
    return sendJson<unknown>(`/agents/${segment(id)}/run`, 'POST', body).then((value) =>
      agentResponseSchema.parse(value),
    );
  },

  /** Opens the system file chooser on the server; resolves the chosen absolute path, or null when cancelled (ADR-0052). */
  pickAttachment(): Promise<string | null> {
    if (apiMode === 'mock') return Promise.resolve('/Users/demo/Documents/spec.pdf');
    return sendJson<unknown>('/agents/attachments/pick', 'POST', {}).then((value) =>
      pickAttachmentResponseSchema.parse(value).path,
    );
  },

  /** Resolves an absolute file path to an attachment reference (ADR-0049); a relative path is a 400. */
  attachPath(path: string): Promise<AttachmentRef> {
    if (apiMode === 'mock') {
      if (!path.startsWith('/')) return Promise.reject(new Error('Attachment path must be absolute.'));
      const name = path.split('/').filter(Boolean).at(-1) ?? path;
      return Promise.resolve({ id: `mock-${name}`, name, absolutePath: path,
        mediaType: 'application/octet-stream', status: 'ready' as const });
    }
    return sendJson<unknown>('/agents/attachments', 'POST', { path }).then((value) =>
      attachmentRefSchema.parse(value),
    );
  },

  /** Starts a run in the background: the conversation id comes back at once, and the progress is read
   *  from the conversation as the agent works. */
  startAgent(id: string, request: AgentRequest): Promise<AgentStartResponse> {
    const body = agentRequestSchema.parse(request);
    if (apiMode === 'mock') {
      const response = mockAgentResponse(body);
      mockRecordChatSession(id, body, response);
      return Promise.resolve({ conversationId: body.conversationId ?? response.session, agent: id });
    }
    return sendJson<unknown>(`/agents/${segment(id)}/start`, 'POST', body).then((value) =>
      agentStartResponseSchema.parse(value),
    );
  },

  /** Stops the run in flight for a conversation; `stopped` is false when none was running. */
  stopAgentRun(conversationId: string): Promise<AgentRunStop> {
    if (apiMode === 'mock') return Promise.resolve({ stopped: false });
    return sendJson<unknown>(`/agents/runs/${segment(conversationId)}/stop`, 'POST', {}).then((value) =>
      agentRunStopSchema.parse(value),
    );
  },

  /** Sends the user's answer to a question the run asked; `answered` is false when it no longer waits. */
  answerAgentQuestion(conversationId: string, answer: QuestionAnswer): Promise<AnswerQuestionResponse> {
    if (apiMode === 'mock') return Promise.resolve({ answered: false });
    return sendJson<unknown>(`/agents/runs/${segment(conversationId)}/answer`, 'POST', answer).then((value) =>
      answerQuestionResponseSchema.parse(value),
    );
  },

  chatSessions(): Promise<ChatSessionSummary[]> {
    if (apiMode === 'mock') return Promise.resolve(mockChatSessions());
    return getJson<unknown>('/chat/sessions').then((value) => chatSessionListSchema.parse(value));
  },

  chatSession(id: string): Promise<ChatSession> {
    if (apiMode === 'mock') return Promise.resolve(mockGetChatSession(id));
    return getJson<unknown>(`/chat/sessions/${segment(id)}`).then((value) => chatSessionSchema.parse(value));
  },

  renameChatSession(id: string, title: string): Promise<ChatSession> {
    const body = renameChatSessionSchema.parse({ title });
    if (apiMode === 'mock') return Promise.resolve(mockRenameChatSession(id, body.title));
    return sendJson<unknown>(`/chat/sessions/${segment(id)}`, 'PATCH', body).then((value) => chatSessionSchema.parse(value));
  },

  /** Forgets one agent session recorded in server memory; its chat conversation is kept. */
  deleteAgentSession(id: string): Promise<string> {
    if (apiMode === 'mock') return Promise.resolve(id);
    return deleteJson<unknown>(`/sessions/${segment(id)}`).then((value) =>
      deleteAgentSessionResultSchema.parse(value).deleted,
    );
  },

  /** Forgets every agent session recorded in server memory; chat conversations are kept. */
  clearAgentSessions(): Promise<number> {
    if (apiMode === 'mock') return Promise.resolve(0);
    return deleteJson<unknown>('/sessions').then((value) =>
      clearAgentSessionsResultSchema.parse(value).cleared,
    );
  },

  /** Removes every stored chat conversation under `.fluid-coding/sessions`. */
  clearChatSessions(): Promise<number> {
    if (apiMode === 'mock') return Promise.resolve(0);
    return deleteJson<unknown>('/chat/sessions').then((value) =>
      clearChatSessionsResultSchema.parse(value).cleared,
    );
  },

  deleteChatSession(id: string): Promise<string> {
    if (apiMode === 'mock') return Promise.resolve(mockDeleteChatSession(id));
    return deleteJson<unknown>(`/chat/sessions/${segment(id)}`).then((value) =>
      deleteChatSessionResultSchema.parse(value).deleted,
    );
  },

  applyEdit(id: string, trust: AgentTrustMode): Promise<ApplyEditResult> {
    const body = applyEditRequestSchema.parse({ trust });
    if (apiMode === 'mock') return Promise.resolve(mockApplyEdit(id, body.trust));
    return sendJson<unknown>(`/edits/${segment(id)}/apply`, 'POST', body).then((value) =>
      applyEditResultSchema.parse(value),
    );
  },

  checkpoints(): Promise<CheckpointList> {
    if (apiMode === 'mock') return Promise.resolve(mockCheckpoints());
    return getJson<unknown>('/checkpoints').then((value) => checkpointListSchema.parse(value));
  },

  restoreCheckpoint(id: string): Promise<RestoreCheckpointResult> {
    if (apiMode === 'mock') return Promise.resolve(mockRestoreCheckpoint(id));
    return sendJson<unknown>(`/checkpoints/${segment(id)}/restore`, 'POST', {}).then((value) =>
      restoreCheckpointResultSchema.parse(value),
    );
  },

  languageProviders(): Promise<LanguageProviderManifests> {
    if (apiMode === 'mock') return Promise.resolve(mockLanguageProviders());
    return getJson<unknown>('/languages/plugins').then((value) =>
      languageProviderManifestsSchema.parse(value),
    );
  },

  languageQuery(query: LanguageQuery): Promise<LanguageQueryResult> {
    const body = languageQuerySchema.parse(query);
    if (apiMode === 'mock') return Promise.resolve(mockLanguageQuery(body));
    return sendJson<unknown>('/languages/query', 'POST', body).then((value) =>
      languageQueryResultSchema.parse(value),
    );
  },

  narrativePlugins(): Promise<PluginManifest[]> {
    if (apiMode === 'mock') return Promise.resolve(mockNarrativePlugins());
    return getJson<unknown>('/narrative/plugins').then((value) => narrativePluginsSchema.parse(value));
  },

  /** Server-owned tool catalogue; mock mode has no server, so it exposes no tools. */
  tools(): Promise<ToolDescriptor[]> {
    if (apiMode === 'mock') return Promise.resolve([]);
    return getJson<unknown>('/tools').then((value) => toolCatalogSchema.parse(value));
  },

  narrative(id: string, request: NarrativeRequest): Promise<NarrativeResponse> {
    const body = narrativeRequestSchema.parse(request);
    if (apiMode === 'mock') return Promise.resolve(mockNarrative(body));
    return sendJson<unknown>(`/narrative/${segment(id)}`, 'POST', body).then((value) =>
      narrativeResponseSchema.parse(value),
    );
  },
};
