import { z } from 'zod';
import type {
  StructureGraphResponse,
  StructureImpactResponse,
  StructureMatrixResponse,
} from './generated';

// Wire shapes of /api/structure/*. The Rust structs in fluid-core (structure_view.rs) are the source;
// ts-rs generates the declarations in ./generated, and these schemas validate what the server sends
// and must stay assignable to them.

const count = z.number().int().nonnegative();

export const structureStateSchema = z.enum(['indexing', 'ready', 'unsupported', 'failed']);

const headerShape = {
  state: structureStateSchema,
  generation: z.string(),
  modelLanguages: z.array(z.string()),
  analysedLanguage: z.string().optional(),
  skippedLanguages: z.array(z.string()),
  rulesSource: z.enum(['file', 'builtin']).optional(),
  problem: z.object({ code: z.string().min(1), message: z.string() }).optional(),
};

const matrixSchema = z.object({
  layers: z.array(z.object({ id: z.string(), label: z.string(), order: count })),
  domains: z.array(z.string()),
  cells: z.array(
    z.object({
      id: z.string(),
      layer: z.string(),
      domain: z.string(),
      size: count,
      members: z.array(z.string()),
    }),
  ),
  edges: z.array(
    z.object({ from: count, targets: z.array(z.object({ to: count, weight: count })) }),
  ),
  kindEdges: z.array(z.object({ from: count, to: count, kind: z.string(), weight: count })),
  placed: count,
});

const graphSchema = z.object({
  nodes: z.array(
    z.object({
      key: z.string(),
      name: z.string(),
      kind: z.string(),
      cell: z.string(),
      file: z.string(),
      line: count,
    }),
  ),
  edges: z.array(z.object({ from: z.string(), to: z.string(), kind: z.string(), weight: count })),
  totalNodes: count,
  totalEdges: count,
});

const impactSchema = z.object({
  base: z.string(),
  changedFiles: count,
  changed: z.array(z.string()),
  reached: z.array(
    z.object({ key: z.string(), name: z.string(), cell: z.string(), distance: count }),
  ),
  cells: z.array(
    z.object({ cell: z.string(), changed: count, reached: count, minDistance: count }),
  ),
});

export const structureMatrixResponseSchema = z.object({
  ...headerShape,
  matrix: matrixSchema.optional(),
}) satisfies z.ZodType<StructureMatrixResponse>;

export const structureGraphResponseSchema = z.object({
  ...headerShape,
  graph: graphSchema.optional(),
}) satisfies z.ZodType<StructureGraphResponse>;

export const structureImpactResponseSchema = z.object({
  ...headerShape,
  impact: impactSchema.optional(),
}) satisfies z.ZodType<StructureImpactResponse>;

export type {
  StructureGraphResponse,
  StructureImpactResponse,
  StructureMatrixResponse,
  StructureState,
} from './generated';
