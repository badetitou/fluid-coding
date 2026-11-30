import type { HealthSnapshot } from '../app/health';
import type {
  Cell,
  CheckResult,
  Edge,
  FileChange,
  FileTreeNode,
  Glyph,
  Session,
  TagRow,
} from '../mock/data';

/** Where the workspace data came from. `mock` is demo data for `pnpm dev` only. */
export type WorkspaceSource = 'mock' | 'real' | 'demo';

export interface RepoInfo {
  name: string;
  owner: string | null;
  remoteUrl: string | null;
  branch: string | null;
  ahead: number | null;
  base: string | null;
  root: string | null;
}

/** Everything the coding shell renders. Built once per generation; never read from mock files at runtime. */
export interface WorkspaceData {
  source: WorkspaceSource;
  projectId: string | null;
  generation: string;
  /** Server facts from `/api/health`; null in local demo mode, where no server exists. */
  health: HealthSnapshot | null;
  warnings: string[];
  repo: RepoInfo;
  layers: { id: string; label: string; order: number }[];
  domains: string[];
  cells: Cell[];
  edges: Edge[];
  glyphs: Record<string, Glyph[]>;
  tags: TagRow[];
  fileChanges: FileChange[];
  /** Same files, shaped by `fluid-core`; React only flattens and renders the rows. */
  fileTree: FileTreeNode[];
  checks: CheckResult[];
  sessions: Session[];
}
