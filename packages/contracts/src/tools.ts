import { z } from 'zod';

// Mirror of `fluid_core::ToolDescriptor`: the server owns the catalogue, this only validates the
// untrusted HTTP response. No aspirational MCP names are declared here.

export type ToolAccess = 'read' | 'browse' | 'write';

export interface ToolDescriptor {
  name: string;
  summary: string;
  access: ToolAccess;
  /** Comma-separated parameter names; optional parameters end in `?`. */
  params: string;
}

export const toolAccessSchema = z.enum(['read', 'browse', 'write']) satisfies z.ZodType<ToolAccess>;

export const toolDescriptorSchema = z.object({
  name: z.string().min(1),
  summary: z.string().min(1),
  access: toolAccessSchema,
  params: z.string(),
}) satisfies z.ZodType<ToolDescriptor>;

export const toolCatalogSchema = z.array(toolDescriptorSchema);
