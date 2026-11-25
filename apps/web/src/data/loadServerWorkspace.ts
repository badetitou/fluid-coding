import {
  agentSessionSchema,
  codeGraphSchema,
  codeMatrixSchema,
  impactSchema,
  changedFileSchema,
  repoViewSchema,
  reviewCheckSchema,
  tagAssignmentSchema,
} from '@fluid-coding/contracts';
import { getJson } from '../api/client';
import { parseHealth } from '../app/health';
import { serverWorkspace } from './serverWorkspace';
import type { WorkspaceData } from './workspace';

/** Loads and validates the workspace from the Rust server in parallel. */
export async function loadServerWorkspace(): Promise<WorkspaceData> {
  const [healthRaw, matrixRaw, impactRaw, graphRaw, tagsRaw, changesRaw, checksRaw, sessionsRaw, repoRaw] =
    await Promise.all([
      getJson<unknown>('/health'),
      getJson<unknown>('/matrix'),
      getJson<unknown>('/impact'),
      getJson<unknown>('/graph'),
      getJson<unknown>('/tags'),
      getJson<unknown>('/changes'),
      getJson<unknown>('/checks'),
      getJson<unknown>('/sessions'),
      getJson<unknown>('/repo'),
    ]);
  const health = parseHealth(healthRaw);
  if (!health) throw new Error('/health response is not recognized');
  return serverWorkspace({
    health,
    matrix: codeMatrixSchema.parse(matrixRaw),
    impact: impactSchema.parse(impactRaw),
    graph: codeGraphSchema.parse(graphRaw),
    tags: tagAssignmentSchema.array().parse(tagsRaw),
    changes: changedFileSchema.array().parse(changesRaw),
    checks: reviewCheckSchema.array().parse(checksRaw),
    sessions: agentSessionSchema.array().parse(sessionsRaw),
    repo: repoViewSchema.parse(repoRaw),
  });
}
