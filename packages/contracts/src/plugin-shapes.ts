import { z } from 'zod';
import type { PluginAnnotations, PluginFindings, PluginGroups } from './generated';

// Review display shapes of `PluginResult.data` (ADR-0066 section 1): `groups`, `annotations` and
// `findings`. The Rust structs are in `fluid-core` (`plugins/result_shapes.rs`); the invariants below
// are checked here, on the untrusted side. A shape that breaks one is drawn as the JSON tree.
// Shared fixture: `fixtures/contracts/plugin-result-views.json`.

const count = z.number().int().nonnegative();

// ---------------------------------------------------------------- groups

/** Exactly the keys of ADR-0065's `FileStatus`; any other spelling is refused. */
const statusCountsSchema = z
  .object({ viewed: count, skimmed: count, changed: count, unviewed: count, total: count })
  .strict()
  .refine((c) => c.viewed + c.skimmed + c.changed + c.unviewed === c.total, {
    message: 'statuses must sum to total',
  });
type Status = z.infer<typeof statusCountsSchema>;

const progressSchema = z.object({ files: statusCountsSchema, entities: statusCountsSchema }).strict();
type Progress = z.infer<typeof progressSchema>;
const countsSchema = z.object({ files: count, entities: count }).strict();
type Counts = z.infer<typeof countsSchema>;

const groupFileSchema = z.object({
  path: z.string().min(1),
  entities: count,
  state: z.enum(['unviewed', 'viewed', 'skimmed', 'changed']).optional(),
});

const cellSchema = z.object({
  id: z.string().min(1),
  label: z.string(),
  counts: countsSchema,
  progress: progressSchema.optional(),
  files: z.array(groupFileSchema),
  filesShown: count,
  filesTotal: count,
});

const layerSchema = z.object({
  id: z.string().min(1),
  label: z.string(),
  counts: countsSchema,
  progress: progressSchema.optional(),
  cells: z.array(cellSchema),
  cellsShown: count,
  cellsTotal: count,
});

interface Node {
  counts: Counts;
  progress?: Progress | undefined;
}

const KEYS = ['viewed', 'skimmed', 'changed', 'unviewed', 'total'] as const;

function sumStatus(parts: Status[]): Status {
  const sum = { viewed: 0, skimmed: 0, changed: 0, unviewed: 0, total: 0 };
  for (const part of parts) for (const key of KEYS) sum[key] += part[key];
  return sum;
}

/** Whether `parent` is the sum of `children`, and its progress agrees with its counts. */
function addsUp(parent: Node, children: Node[], complete: boolean): boolean {
  const { counts, progress } = parent;
  if (progress && (progress.files.total !== counts.files || progress.entities.total !== counts.entities)) return false;
  if (children.some((child) => (child.progress === undefined) !== (progress === undefined))) return false;
  if (!complete) return true;
  const files = children.reduce((sum, child) => sum + child.counts.files, 0);
  const entities = children.reduce((sum, child) => sum + child.counts.entities, 0);
  if (counts.files !== files || counts.entities !== entities) return false;
  if (!progress) return true;
  const rolled = {
    files: sumStatus(children.map((child) => (child.progress as Progress).files)),
    entities: sumStatus(children.map((child) => (child.progress as Progress).entities)),
  };
  return KEYS.every((key) => rolled.files[key] === progress.files[key] && rolled.entities[key] === progress.entities[key]);
}

export const pluginGroupsSchema = z
  .object({
    view: z.literal('groups'),
    by: z.array(z.string()),
    scope: z.string(),
    counts: countsSchema,
    progress: progressSchema.optional(),
    layers: z.array(layerSchema),
    layersTotal: count,
    // Delete-only files and changed files in no cell (Change Shape, #291); both absent when not reported.
    deletedFiles: z.array(z.string().min(1)).optional(),
    deletedShown: count.optional(),
    deletedTotal: count.optional(),
    unplacedFiles: count.optional(),
  })
  .superRefine((groups, ctx) => {
    const issue = (message: string) => ctx.addIssue({ code: 'custom', message });
    if (groups.deletedFiles && (groups.deletedShown !== groups.deletedFiles.length || (groups.deletedTotal ?? 0) < groups.deletedShown)) {
      issue('deleted files: bad shown or total');
    }
    if (groups.layers.length > groups.layersTotal) issue('layers exceed layersTotal');
    if (!addsUp(groups, groups.layers, groups.layers.length === groups.layersTotal)) issue('layers do not add up');
    for (const layer of groups.layers) {
      if (layer.cells.length !== layer.cellsShown || layer.cellsShown > layer.cellsTotal) issue(`layer ${layer.id}: bad cell counts`);
      if (!addsUp(layer, layer.cells, layer.cellsShown === layer.cellsTotal)) issue(`layer ${layer.id} does not add up`);
      for (const cell of layer.cells) {
        if (cell.files.length !== cell.filesShown || cell.filesShown > cell.filesTotal) issue(`cell ${cell.id}: bad file counts`);
        if (cell.progress && (cell.progress.files.total !== cell.counts.files || cell.progress.entities.total !== cell.counts.entities)) {
          issue(`cell ${cell.id}: progress totals differ from counts`);
        }
        if (cell.filesShown === cell.filesTotal && cell.files.length !== cell.counts.files) issue(`cell ${cell.id}: files differ from counts`);
      }
    }
  }) satisfies z.ZodType<PluginGroups>;

// ---------------------------------------------------------------- annotations

const annotationBase = z.object({
  id: z.string().min(1),
  path: z.string().min(1),
  side: z.enum(['new', 'old']),
  line: count,
  endLine: count.optional(),
  kind: z.enum(['chip', 'fold']),
  label: z.string(),
  detail: z.string().optional(),
  foldReason: z.enum(['rename', 'move', 'deletion', 'format']).optional(),
  confidence: z.enum(['exact', 'likely', 'low']),
  approximate: z.boolean(),
  source: z.string().min(1),
});

type AnnotationFields = z.infer<typeof annotationBase>;

/** The rules of one anchor: a fold spans `line..endLine`, an approximate one is never `exact`. */
function checkAnnotation(a: AnnotationFields, issue: (message: string) => void): void {
  if (a.approximate && a.confidence === 'exact') issue(`${a.id}: approximate forbids exact`);
  if (a.kind === 'fold') {
    if (a.endLine === undefined || a.endLine < a.line) issue(`${a.id}: a fold needs endLine >= line`);
    if (a.foldReason === undefined) issue(`${a.id}: a fold needs a foldReason`);
  } else if (a.endLine !== undefined || a.foldReason !== undefined) {
    issue(`${a.id}: a chip has no endLine or foldReason`);
  }
}

/** `shown` is the array length and never above `total`. */
function checkCounts(list: unknown[], shown: number, total: number, issue: (message: string) => void): void {
  if (shown !== list.length) issue('shown must equal the list length');
  if (shown > total) issue('shown exceeds total');
}

export const annotationSchema = annotationBase.superRefine((a, ctx) =>
  checkAnnotation(a, (message) => ctx.addIssue({ code: 'custom', message })),
);

export const pluginAnnotationsSchema = z
  .object({
    view: z.literal('annotations'),
    scope: z.string(),
    annotations: z.array(annotationBase),
    shown: count,
    total: count,
  })
  .superRefine((answer, ctx) => {
    const issue = (message: string) => ctx.addIssue({ code: 'custom', message });
    checkCounts(answer.annotations, answer.shown, answer.total, issue);
    if (new Set(answer.annotations.map((a) => a.id)).size !== answer.annotations.length) issue('annotation ids must be unique');
    for (const a of answer.annotations) checkAnnotation(a, issue);
  }) satisfies z.ZodType<PluginAnnotations>;

// ---------------------------------------------------------------- findings

export const findingStateSchema = z.enum(['verified', 'grounded', 'unverified']);

export const findingSchema = annotationBase.extend({
  rule: z.string().min(1),
  ruleSummary: z.string(),
  state: findingStateSchema,
  repeatKey: z.string().min(1),
});

export const pluginFindingsSchema = z
  .object({
    view: z.literal('findings'),
    scope: z.string(),
    findings: z.array(findingSchema),
    shown: count,
    total: count,
    rules: z.array(z.object({ rule: z.string().min(1), shown: count, total: count })),
    // What the producer dropped before the answer (the AI review states every drop).
    dropped: z.object({ ungrounded: count, unknownRule: count, duplicates: count, malformed: count }).optional(),
  })
  .superRefine((answer, ctx) => {
    const issue = (message: string) => ctx.addIssue({ code: 'custom', message });
    checkCounts(answer.findings, answer.shown, answer.total, issue);
    if (new Set(answer.findings.map((f) => f.id)).size !== answer.findings.length) issue('finding ids must be unique');
    for (const finding of answer.findings) checkAnnotation(finding, issue);
    for (const rule of answer.rules) if (rule.shown > rule.total) issue(`rule ${rule.rule}: shown exceeds total`);
  }) satisfies z.ZodType<PluginFindings>;

export type { PluginAnnotations, PluginFindings, PluginGroups } from './generated';
