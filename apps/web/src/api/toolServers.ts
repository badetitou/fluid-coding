import { toolServersViewSchema, type ToolServersView } from '@fluid-coding/contracts';
import { apiMode, getJson } from './client';

/** The MCP servers the next agent run declares. Mock mode has no tool plugins to list. */
export function toolServersView(): Promise<ToolServersView> {
  if (apiMode === 'mock') return Promise.resolve({ servers: [] });
  return getJson<unknown>('/tool-servers').then((value) => toolServersViewSchema.parse(value));
}
