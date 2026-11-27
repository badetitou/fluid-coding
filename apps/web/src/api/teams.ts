import { teamsDocumentSchema, type Team } from '@fluid-coding/contracts';
import { apiMode, getJson, sendJson } from './client';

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
      return structuredClone(mockTeams);
    }
    const value = await sendJson<unknown>('/teams', 'PUT', body);
    return teamsDocumentSchema.parse(value).teams;
  },
};
