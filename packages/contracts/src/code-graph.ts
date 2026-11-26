import { z } from 'zod';

// The normalized code graph. Adapters (Model, Structure, PLexus, git) translate
// their own wire formats into these shapes. Property names are camelCase here;
// the wire formats keep their own casing.

export const languageSchema = z.string().min(1); // 'typescript' | 'java' | 'pharo' | ...
export const entityKindSchema = z.enum([
  'package',
  'namespace',
  'class',
  'interface',
  'trait',
  'method',
  'field',
  'file',
  'unknown',
]);

export const rangeSchema = z.object({
  startLine: z.number().int().nonnegative(),
  startColumn: z.number().int().nonnegative(),
  endLine: z.number().int().nonnegative(),
  endColumn: z.number().int().nonnegative(),
});
export type SourceRange = z.infer<typeof rangeSchema>;

export const entityRoleSchema = z.enum(['source', 'test', 'build-script']);
export type EntityRole = z.infer<typeof entityRoleSchema>;

export const codeEntitySchema = z.object({
  /** Stable across builds when the provider can guarantee it (SCIP, Pharo key). */
  key: z.string().min(1),
  kind: entityKindSchema,
  name: z.string().min(1),
  language: languageSchema.optional(),
  file: z.string().optional(),
  range: rangeSchema.optional(),
  parentKey: z.string().optional(),
  external: z.boolean().default(false),
  /** Computed server-side from the file path; absent means `source`. */
  role: entityRoleSchema.optional(),
});
export type CodeEntity = z.infer<typeof codeEntitySchema>;

export const relationKindSchema = z.enum([
  'calls',
  'references',
  'inherits',
  'implements',
  'imports',
  'contains',
  'remote',
  'extends',
]);
export type RelationKind = z.infer<typeof relationKindSchema>;

export const codeRelationSchema = z.object({
  from: z.string().min(1),
  to: z.string().min(1),
  kind: relationKindSchema,
  weight: z.number().int().positive().default(1),
  provenance: z.enum(['scip', 'tree-sitter', 'live', 'manual']).optional(),
});
export type CodeRelation = z.infer<typeof codeRelationSchema>;

export const layerSchema = z.object({
  id: z.string().min(1),
  label: z.string().min(1),
  order: z.number().int().nonnegative(),
});
export type Layer = z.infer<typeof layerSchema>;

export const matrixCellSchema = z.object({
  id: z.string().min(1), // "<layer>:<domain>"
  layer: z.string().min(1),
  domain: z.string().min(1),
  size: z.number().int().nonnegative(),
  symbolKeys: z.array(z.string()).default([]),
});
export type MatrixCell = z.infer<typeof matrixCellSchema>;

export const matrixEdgeSchema = z.object({
  from: z.string().min(1), // cell id
  to: z.string().min(1), // cell id
  weight: z.number().int().positive().default(1),
});
export type MatrixEdge = z.infer<typeof matrixEdgeSchema>;

export const codeMatrixSchema = z.object({
  generation: z.string().min(1),
  lens: z.string().min(1).default('layer-domain'),
  layers: z.array(layerSchema),
  domains: z.array(z.string().min(1)),
  cells: z.array(matrixCellSchema),
  edges: z.array(matrixEdgeSchema).default([]),
  stats: z
    .object({
      files: z.number().int().nonnegative(),
      symbols: z.number().int().nonnegative(),
      edges: z.number().int().nonnegative(),
      elapsedMs: z.number().nonnegative(),
    })
    .partial()
    .optional(),
  warnings: z.array(z.string()).default([]),
});
export type CodeMatrix = z.infer<typeof codeMatrixSchema>;

export const impactedCellSchema = z.object({
  id: z.string().min(1),
  distance: z.number().int().nonnegative(),
});
export type ImpactedCell = z.infer<typeof impactedCellSchema>;

export const impactSchema = z.object({
  base: z.string().min(1),
  /** Rust omits `head` when it is None; a working tree is therefore null. */
  head: z.string().nullable().default(null),
  changedFiles: z.array(z.string()).default([]),
  changedSymbols: z.array(z.string()).default([]),
  changedCells: z.array(z.string()).default([]),
  impactedCells: z.array(impactedCellSchema).default([]),
  warnings: z.array(z.string()).default([]),
});
export type Impact = z.infer<typeof impactSchema>;

export const codeGraphSchema = z.object({
  entities: z.array(codeEntitySchema).default([]),
  relations: z.array(codeRelationSchema).default([]),
});
export type CodeGraph = z.infer<typeof codeGraphSchema>;
