import type { InspectResponse } from '@fluid-coding/contracts';

/** Mock answer of `GET /api/inspect` for `pnpm dev` without a server: one entity of each section state. */
export function mockInspect(key: string): InspectResponse {
  const name = key.split(/[:#/.\s]+/).filter(Boolean).pop() ?? key;
  return {
    header: { key, name, kind: 'function', container: ['fluid_server', 'agents'], file: 'crates/fluid-server/src/agents/run.rs', line: 42 },
    generation: 'model:mock',
    sections: [
      {
        id: 'placement', title: 'Placement', source: 'structure', state: 'ready',
        data: { view: 'metrics', items: [{ label: 'Layer', value: 'server' }, { label: 'Domain', value: 'agents' }, { label: 'Cell', value: 'server:agents' }] },
      },
      {
        id: 'edges', title: 'Callers and callees', source: 'model', state: 'ready',
        data: {
          view: 'table', columns: ['Direction', 'Entity', 'Kind'], shown: 2, total: 7, scope: 'direct calls',
          rows: [['callee', 'AcpClient::spawn', 'function'], ['caller', 'routes::start_agent', 'function']],
        },
      },
      { id: 'coverage', title: 'Coverage', source: 'process plugin coverage', state: 'failed', problem: { code: 'timeout', message: 'the plugin did not answer within 5 s' }, data: null },
      { id: 'review', title: 'Review', source: 'review-state', state: 'unsupported', problem: { code: 'kind_unsupported', message: 'not available for functions' }, data: null },
    ],
  };
}
