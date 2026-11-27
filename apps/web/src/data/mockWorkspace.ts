import {
  cells,
  checks,
  domains,
  edges,
  fileChanges,
  fileTree,
  glyphs,
  layers,
  repo,
  sessions,
  tags,
} from '../mock/data';
import type { WorkspaceData } from './workspace';

/** Demo workspace for `pnpm dev` without VITE_API_MODE=server. Loaded as its own chunk. */
export const mockWorkspace: WorkspaceData = {
  source: 'mock',
  projectId: 'fluid-coding-demo',
  generation: 'g-0128',
  // Demo mode has no server to report health; the status bar says so instead of faking counts.
  health: null,
  warnings: [],
  repo: {
    name: repo.name,
    owner: repo.owner,
    remoteUrl: repo.remoteUrl,
    branch: repo.branch,
    ahead: repo.ahead,
    base: repo.base,
    root: repo.root,
  },
  layers,
  domains,
  cells,
  edges,
  glyphs,
  tags,
  fileChanges,
  fileTree,
  checks,
  sessions,
};
