import {
  agentSessionSchema,
  changesResponseSchema,
  repoViewSchema,
  reviewCheckSchema,
} from '@fluid-coding/contracts';
import { getJson } from '../api/client';
import { parseHealth } from '../app/health';
import { serverWorkspace } from './serverWorkspace';
import type { WorkspaceData } from './workspace';

/** Loads and validates the workspace from the Rust server in parallel. */
export async function loadServerWorkspace(): Promise<WorkspaceData> {
  const [healthRaw, changesRaw, checksRaw, sessionsRaw, repoRaw] =
    await Promise.all([
      getJson<unknown>('/health'),
      getJson<unknown>('/changes'),
      getJson<unknown>('/checks'),
      getJson<unknown>('/sessions'),
      getJson<unknown>('/repo'),
    ]);
  const health = parseHealth(healthRaw);
  if (!health) throw new Error('/health response is not recognized');
  return serverWorkspace({
    health,
    changes: changesResponseSchema.parse(changesRaw),
    checks: reviewCheckSchema.array().parse(checksRaw),
    sessions: agentSessionSchema.array().parse(sessionsRaw),
    repo: repoViewSchema.parse(repoRaw),
  });
}
