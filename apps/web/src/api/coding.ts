import {
  agentPluginsSchema,
  agentRequestSchema,
  agentResponseSchema,
  applyEditRequestSchema,
  applyEditResultSchema,
  checkpointListSchema,
  languageProviderManifestsSchema,
  languageQueryResultSchema,
  languageQuerySchema,
  narrativePluginsSchema,
  narrativeRequestSchema,
  narrativeResponseSchema,
  restoreCheckpointResultSchema,
  type AgentRequest,
  type AgentResponse,
  type AgentTrustMode,
  type ApplyEditResult,
  type CheckpointList,
  type LanguageProviderManifests,
  type LanguageQuery,
  type LanguageQueryResult,
  type NarrativeRequest,
  type NarrativeResponse,
  type PluginManifest,
  type RestoreCheckpointResult,
} from '@fluid-coding/contracts';
import { apiMode, getJson, sendJson } from './client';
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
} from '../lib/mockCoding';

const segment = (value: string): string => encodeURIComponent(value);

/** Validated seam for the chat-editing, language-provider and narrative routes. */
export const codingApi = {
  agentPlugins(): Promise<PluginManifest[]> {
    if (apiMode === 'mock') return Promise.resolve(mockAgentPlugins());
    return getJson<unknown>('/agents/plugins').then((value) => agentPluginsSchema.parse(value));
  },

  runAgent(id: string, request: AgentRequest): Promise<AgentResponse> {
    const body = agentRequestSchema.parse(request);
    if (apiMode === 'mock') return Promise.resolve(mockAgentResponse(body));
    return sendJson<unknown>(`/agents/${segment(id)}/run`, 'POST', body).then((value) =>
      agentResponseSchema.parse(value),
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

  narrative(id: string, request: NarrativeRequest): Promise<NarrativeResponse> {
    const body = narrativeRequestSchema.parse(request);
    if (apiMode === 'mock') return Promise.resolve(mockNarrative(body));
    return sendJson<unknown>(`/narrative/${segment(id)}`, 'POST', body).then((value) =>
      narrativeResponseSchema.parse(value),
    );
  },
};
