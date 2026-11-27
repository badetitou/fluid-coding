import { z } from 'zod';

// Wire shapes for the server's review and code-page endpoints: /api/changes, /api/checks,
// /api/sessions and /api/miller. Rust structs serialize to these names (camelCase).

const count = z.number().int().nonnegative();

export const changedLineSchema = z.object({
  kind: z.enum(['ctx', 'add', 'del', 'hunk']),
  old: count.optional(),
  new: count.optional(),
  text: z.string(),
});
export type ChangedLine = z.infer<typeof changedLineSchema>;

const changeStatusSchema = z.enum(['added', 'modified', 'deleted']);

export const changedFileSchema = z.object({
  path: z.string().min(1),
  status: changeStatusSchema,
  additions: count,
  deletions: count,
  lines: z.array(changedLineSchema),
});
export type ChangedFile = z.infer<typeof changedFileSchema>;

export const changeNodeKindSchema = z.enum(['folder', 'file']);
export type ChangeNodeKind = z.infer<typeof changeNodeKindSchema>;

/** One row of the Changes tree, shaped by `fluid-core`; `path` is always the full relative path. */
export interface ChangeTreeNode {
  path: string;
  label: string;
  kind: ChangeNodeKind;
  status?: z.infer<typeof changeStatusSchema>;
  additions: number;
  deletions: number;
  files: number;
  children: ChangeTreeNode[];
}

export const changeTreeNodeSchema: z.ZodType<ChangeTreeNode> = z.lazy(() =>
  z.object({
    path: z.string().min(1),
    label: z.string().min(1),
    kind: changeNodeKindSchema,
    status: changeStatusSchema.optional(),
    additions: count,
    deletions: count,
    files: count,
    children: z.array(changeTreeNodeSchema),
  }),
);

/** `GET /api/changes` answers both modes in one batched request, never two git diffs. */
export const changesResponseSchema = z.object({
  files: z.array(changedFileSchema),
  tree: z.array(changeTreeNodeSchema),
});
export type ChangesResponse = z.infer<typeof changesResponseSchema>;

export const reviewCheckSchema = z.object({
  id: z.string().min(1),
  label: z.string().min(1),
  status: z.enum(['pass', 'warn', 'fail']),
  message: z.string().optional(),
  evidence: z.array(z.string()).default([]),
});
export type ReviewCheck = z.infer<typeof reviewCheckSchema>;

export const agentSessionSchema = z.object({
  id: z.string().min(1),
  provider: z.string().min(1),
  /** Null when the run did not report its model. */
  model: z.string().nullable(),
  title: z.string(),
  status: z.enum(['review', 'applied', 'watching', 'idle']),
  files: count,
  /** Null when the run did not report line counts. */
  additions: count.nullable(),
  deletions: count.nullable(),
  note: z.string(),
});
export type AgentSession = z.infer<typeof agentSessionSchema>;

/** Answer of `DELETE /api/sessions/{id}`: the id that was forgotten. */
export const deleteAgentSessionResultSchema = z.object({ deleted: z.string().min(1) });
/** Answer of `DELETE /api/sessions`: how many recorded sessions were forgotten. */
export const clearAgentSessionsResultSchema = z.object({ cleared: z.number().int().nonnegative() });

export const millerEntrySchema = z.object({
  key: z.string().min(1),
  name: z.string().min(1),
  file: z.string(),
  tags: z.array(z.string()),
});
export type MillerEntry = z.infer<typeof millerEntrySchema>;

export const millerSchema = z.object({
  packages: z.array(z.object({ name: z.string().min(1), count })),
  selectedPackage: z.string().nullable(),
  classes: z.array(millerEntrySchema),
  selectedClass: z.string().nullable(),
  methods: z.array(millerEntrySchema),
  file: z.string().nullable(),
  code: z.array(z.object({ n: count, text: z.string() })),
});
export type Miller = z.infer<typeof millerSchema>;

/** `/api/repo`: the active repo's name, root, remote, branch and distance from the base. Null when unknown. */
export const repoViewSchema = z.object({
  name: z.string().nullable(),
  root: z.string().nullable(),
  remoteUrl: z.string().nullable(),
  branch: z.string().nullable(),
  ahead: count.nullable(),
  base: z.string().min(1),
});
export type RepoView = z.infer<typeof repoViewSchema>;
