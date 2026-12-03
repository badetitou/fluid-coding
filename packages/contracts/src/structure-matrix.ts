import { z } from 'zod';
import type {
  StructureCell,
  StructureDomainNode,
  StructureEdgeGroup,
  StructureLayer,
  StructureMatrix,
  StructureMatrixStats,
  StructureProject,
} from './generated';

// Boundary schema for the canonical Structure matrix. The Rust structs are the source of truth;
// this checks untrusted JSON (fixtures, a future HTTP response) without replacing the generated
// types. Nested objects are strict because the Rust counterparts use `deny_unknown_fields`.

const countSchema = z.number().int().nonnegative();
const positiveCountSchema = z.number().int().positive();
const nameSchema = z.string().min(1);

export const structureProjectSchema = z
  .object({
    name: nameSchema,
    root: nameSchema,
    language: nameSchema,
  })
  .strict() satisfies z.ZodType<StructureProject>;

export const structureLayerSchema = z
  .object({
    id: nameSchema,
    label: nameSchema,
    order: countSchema,
  })
  .strict() satisfies z.ZodType<StructureLayer>;

export const structureCellSchema = z
  .object({
    id: nameSchema,
    layer: nameSchema,
    domain: nameSchema,
    files: positiveCountSchema.optional(),
    symbols: positiveCountSchema,
  })
  .strict() satisfies z.ZodType<StructureCell>;

export const structureEdgeGroupSchema = z
  .object({
    from: countSchema,
    targets: z.array(z.tuple([countSchema, positiveCountSchema])),
  })
  .strict() satisfies z.ZodType<StructureEdgeGroup>;

export const structureMatrixStatsSchema = z
  .object({
    files: countSchema,
    symbols: countSchema,
    edges: countSchema,
    elapsed_ms: countSchema,
  })
  .strict() satisfies z.ZodType<StructureMatrixStats>;

export const structureDomainNodeSchema: z.ZodType<StructureDomainNode> = z.lazy(() =>
  z
    .object({
      label: nameSchema,
      domain: nameSchema.optional(),
      size: countSchema,
      children: z.array(structureDomainNodeSchema),
    })
    .strict(),
);

export const structureMatrixSchema = z.object({
  project: nameSchema,
  language: nameSchema,
  projects: z.array(structureProjectSchema).optional(),
  layers: z.array(structureLayerSchema),
  domains: z.array(nameSchema),
  cells: z.array(structureCellSchema),
  edges: z.array(structureEdgeGroupSchema),
  http_edges: z.array(structureEdgeGroupSchema).optional(),
  rpc_edges: z.array(structureEdgeGroupSchema).optional(),
  stats: structureMatrixStatsSchema,
  warnings: z.array(z.string()).optional(),
  generation: countSchema.optional(),
  domain_tree: z.array(structureDomainNodeSchema).optional(),
}) satisfies z.ZodType<StructureMatrix>;
