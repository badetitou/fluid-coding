export type McpAccess = 'read' | 'write';

export interface McpTool {
  name: string;
  summary: string;
  access: McpAccess;
  params: string;
}

export const mcpToolCatalog: McpTool[] = [
  {
    name: 'get_matrix',
    summary: 'Layer × domain matrix for a ref or the working tree.',
    access: 'read',
    params: 'lens?, ref?',
  },
  {
    name: 'cell_symbols',
    summary: 'Symbols inside one or more matrix cells.',
    access: 'read',
    params: 'cells, limit, offset',
  },
  {
    name: 'get_entity',
    summary: 'One entity by stable key, with tags and note.',
    access: 'read',
    params: 'key',
  },
  {
    name: 'get_relations',
    summary: 'Incoming or outgoing relations, depth 1 to 3.',
    access: 'read',
    params: 'key, direction, kind?, depth',
  },
  {
    name: 'get_impact',
    summary: 'Changed cells and distance-weighted impact for a diff.',
    access: 'read',
    params: 'base?, head?',
  },
  {
    name: 'get_diff',
    summary: 'Unified diff for the working tree or a ref pair.',
    access: 'read',
    params: 'base?, head?, path?',
  },
  {
    name: 'list_tags',
    summary: 'Durable tags with provenance, status and notes.',
    access: 'read',
    params: 'status?, target?',
  },
  {
    name: 'propose_tag',
    summary: 'Write a tag proposal; requires trust and is audited.',
    access: 'write',
    params: 'target, tags, evidence?, confidence?',
  },
];

export type ProviderStatus = 'connected' | 'not-running';

export interface ProviderInfo {
  id: string;
  label: string;
  transport: string;
  status: ProviderStatus;
  detail: string;
}

export const providerCatalog: ProviderInfo[] = [
  {
    id: 'opencode',
    label: 'opencode',
    transport: 'MCP · stdio',
    status: 'connected',
    detail: 'local · deepseek',
  },
  {
    id: 'claude-code',
    label: 'Claude Code',
    transport: 'MCP · stdio',
    status: 'connected',
    detail: 'sonnet · review session',
  },
  {
    id: 'pharo',
    label: 'Pharo PLexus',
    transport: 'HTTP · :4000',
    status: 'not-running',
    detail: 'image stopped · live provider',
  },
];

export type TrustMode = 'propose-first' | 'checkpoint' | 'read-only';

export interface TrustModeInfo {
  id: TrustMode;
  label: string;
  summary: string;
}

export const trustModes: TrustModeInfo[] = [
  {
    id: 'propose-first',
    label: 'Propose first',
    summary: 'Agent writes land as proposals. A human accepts tags and patches before they stick.',
  },
  {
    id: 'checkpoint',
    label: 'Checkpoint',
    summary: 'Agents apply directly, but a checkpoint and revert point precedes every write.',
  },
  {
    id: 'read-only',
    label: 'Read only',
    summary: 'Tools may read the graph. Writes are refused and audited in the session log.',
  },
];
