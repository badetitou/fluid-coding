export interface DiffLine {
  kind: 'ctx' | 'add' | 'del' | 'hunk';
  old?: number;
  new?: number;
  text: string;
}

export interface FileChange {
  path: string;
  status: 'added' | 'modified' | 'deleted';
  additions: number;
  deletions: number;
  lines: DiffLine[];
}

/** Pre-shaped by the Rust core in server mode; demo mode carries the same wire shape as a fixture. */
export interface FileTreeNode {
  path: string;
  label: string;
  kind: 'folder' | 'file';
  status?: FileChange['status'];
  additions: number;
  deletions: number;
  files: number;
  children: FileTreeNode[];
}

export interface CheckResult {
  id: string;
  label: string;
  status: 'pass' | 'warn' | 'fail';
  message: string;
  evidence: string[];
}

export interface Session {
  id: string;
  provider: string;
  /** Null when the run did not report its model. */
  model: string | null;
  title: string;
  status: 'review' | 'applied' | 'watching' | 'idle';
  files: number;
  /** Null when the run did not report line counts. */
  additions: number | null;
  deletions: number | null;
  note: string;
}

export { repo } from './repo';

export const fileChanges: FileChange[] = [
  {
    path: 'src/tags/applyTag.ts',
    status: 'modified',
    additions: 12,
    deletions: 4,
    lines: [
      { kind: 'hunk', text: '@@ -1,7 +1,8 @@' },
      { kind: 'ctx', old: 1, new: 1, text: "import { tagAssignmentSchema } from '@fluid-coding/contracts';" },
      { kind: 'ctx', old: 2, new: 2, text: '' },
      { kind: 'ctx', old: 3, new: 3, text: 'export function applyTag(input: unknown) {' },
      { kind: 'ctx', old: 4, new: 4, text: '  const tag = tagAssignmentSchema.parse(input);' },
      { kind: 'del', old: 5, text: '  if (!tag.target) return tag;' },
      { kind: 'add', new: 5, text: "  if (!tag.target.key) throw new Error('A tag needs a stable key');" },
      { kind: 'add', new: 6, text: "  if (tag.status === 'rejected') return tag;" },
      { kind: 'ctx', old: 6, new: 7, text: "  return { ...tag, status: 'accepted' as const };" },
      { kind: 'ctx', old: 7, new: 8, text: '}' },
    ],
  },
  {
    path: 'src/tags/orphans.ts',
    status: 'added',
    additions: 18,
    deletions: 0,
    lines: [
      { kind: 'hunk', text: '@@ -0,0 +1,18 @@' },
      { kind: 'add', new: 1, text: "import type { TagAssignment } from '@fluid-coding/contracts';" },
      { kind: 'add', new: 2, text: '' },
      { kind: 'add', new: 3, text: '/** Tags whose stable key no longer resolves after a refactor. */' },
      { kind: 'add', new: 4, text: 'export function findOrphans(tags: TagAssignment[], keys: string[]) {' },
      { kind: 'add', new: 5, text: '  const known = new Set(keys);' },
      { kind: 'add', new: 6, text: '  return tags.filter((tag) => !known.has(tag.target.key));' },
      { kind: 'add', new: 7, text: '}' },
      { kind: 'add', new: 8, text: '' },
      { kind: 'add', new: 9, text: 'export function describeOrphans(orphans: TagAssignment[]) {' },
      { kind: 'add', new: 10, text: '  return orphans.map((tag) => `${tag.target.name} (${tag.id})`);' },
      { kind: 'add', new: 11, text: '}' },
    ],
  },
  {
    path: 'src/codegraph/SymbolLinker.ts',
    status: 'modified',
    additions: 12,
    deletions: 13,
    lines: [
      { kind: 'hunk', text: '@@ -8,9 +8,10 @@' },
      { kind: 'ctx', old: 8, new: 8, text: 'export class SymbolLinker {' },
      { kind: 'ctx', old: 9, new: 9, text: '  link(modelKey: string, structureKey: string) {' },
      { kind: 'del', old: 10, text: '    return modelKey === structureKey;' },
      { kind: 'add', new: 10, text: '    const byScip = this.byScip.get(modelKey);' },
      { kind: 'add', new: 11, text: '    if (byScip) return byScip;' },
      { kind: 'add', new: 12, text: '    return this.byFileAndName.get(structureKey) ?? null;' },
      { kind: 'ctx', old: 11, new: 13, text: '  }' },
      { kind: 'ctx', old: 12, new: 14, text: '}' },
    ],
  },
];

export const fileTree: FileTreeNode[] = [
  {
    path: 'src',
    label: 'src/',
    kind: 'folder',
    additions: 42,
    deletions: 17,
    files: 3,
    children: [
      {
        path: 'src/codegraph',
        label: 'codegraph/',
        kind: 'folder',
        additions: 12,
        deletions: 13,
        files: 1,
        children: [
          {
            path: 'src/codegraph/SymbolLinker.ts',
            label: 'SymbolLinker.ts',
            kind: 'file',
            status: 'modified',
            additions: 12,
            deletions: 13,
            files: 1,
            children: [],
          },
        ],
      },
      {
        path: 'src/tags',
        label: 'tags/',
        kind: 'folder',
        additions: 30,
        deletions: 4,
        files: 2,
        children: [
          {
            path: 'src/tags/applyTag.ts',
            label: 'applyTag.ts',
            kind: 'file',
            status: 'modified',
            additions: 12,
            deletions: 4,
            files: 1,
            children: [],
          },
          {
            path: 'src/tags/orphans.ts',
            label: 'orphans.ts',
            kind: 'file',
            status: 'added',
            additions: 18,
            deletions: 0,
            files: 1,
            children: [],
          },
        ],
      },
    ],
  },
];

export const checks: CheckResult[] = [
  {
    id: 'layer/business-tags-entry',
    label: 'Layer rule',
    status: 'fail',
    message: 'business/tags must not depend on entry/workspace',
    evidence: ['TagStore imports WorkspaceServer', 'src/tags/TagStore.ts:12'],
  },
  {
    id: 'cycle/codegraph-review',
    label: 'Domain cycle',
    status: 'warn',
    message: 'business/codegraph ↔ business/review',
    evidence: ['CodeGraphService → ChangeBriefBuilder', 'ChangeBriefBuilder → ImpactAnalyzer'],
  },
  {
    id: 'tag/orphans',
    label: 'Orphaned tags',
    status: 'warn',
    message: '2 tags no longer resolve',
    evidence: ['CartStore', 'FileWatcher'],
  },
  {
    id: 'tests/typecheck',
    label: 'Typecheck',
    status: 'pass',
    message: 'pnpm -r typecheck',
    evidence: [],
  },
];

export const sessions: Session[] = [
  {
    id: 's1',
    provider: 'claude-code',
    model: 'sonnet',
    title: 'Add tag orphan detection',
    status: 'review',
    files: 3,
    additions: 42,
    deletions: 17,
    note: 'Ready for review · 1 new check',
  },
  {
    id: 's2',
    provider: 'opencode',
    model: 'deepseek',
    title: 'Structure impact overlay',
    status: 'applied',
    files: 4,
    additions: 120,
    deletions: 31,
    note: 'Applied · 2 checks failing',
  },
  {
    id: 's3',
    provider: 'external',
    model: 'working tree',
    title: 'Unattributed changes',
    status: 'watching',
    files: 1,
    additions: 3,
    deletions: 1,
    note: 'No session registered · ask for a review',
  },
];
