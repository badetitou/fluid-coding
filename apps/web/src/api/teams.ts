import {
  teamsAssistantReplySchema,
  teamsAssistantRequestSchema,
  teamsDocumentSchema,
  type Team,
  type TeamsAssistantReply,
  type TeamsAssistantRequest,
} from '@fluid-coding/contracts';
import { apiMode, getJson, sendJson } from './client';

/** Fired after a save so other views (the dock's team picker) refetch the list. */
export const teamsChangedEvent = 'fluid:teams-changed';

function announceTeamsChanged(): void {
  if (typeof window !== 'undefined') window.dispatchEvent(new Event(teamsChangedEvent));
}

// Mock mode keeps the document in memory so `pnpm dev` without the server still works.
let mockTeams: Team[] = [];

/** Validated seam for GET/PUT /api/teams (`.fluid/teams.json`). */
export const teamsApi = {
  async list(): Promise<Team[]> {
    if (apiMode === 'mock') return structuredClone(mockTeams);
    const value = await getJson<unknown>('/teams');
    return teamsDocumentSchema.parse(value).teams;
  },

  async save(teams: Team[]): Promise<Team[]> {
    const body = teamsDocumentSchema.parse({ teams });
    if (apiMode === 'mock') {
      mockTeams = structuredClone(body.teams);
      announceTeamsChanged();
      return structuredClone(mockTeams);
    }
    const value = await sendJson<unknown>('/teams', 'PUT', body);
    const saved = teamsDocumentSchema.parse(value).teams;
    announceTeamsChanged();
    return saved;
  },
};

/** POST /api/teams/assistant: one chat turn. It only proposes; saving stays on `teamsApi.save`. */
export const teamsAssistantApi = {
  async ask(request: TeamsAssistantRequest): Promise<TeamsAssistantReply> {
    const body = teamsAssistantRequestSchema.parse(request);
    if (apiMode === 'mock') {
      return { reply: 'The assistant needs the server (VITE_API_MODE=server).', proposal: null };
    }
    const value = await sendJson<unknown>('/teams/assistant', 'POST', body);
    return teamsAssistantReplySchema.parse(value);
  },
};
