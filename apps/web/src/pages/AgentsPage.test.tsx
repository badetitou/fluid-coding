import { renderToStaticMarkup } from 'react-dom/server';
import { MemoryRouter } from 'react-router-dom';
import { describe, expect, it, vi } from 'vitest';
import { AgentsPage } from './AgentsPage';

vi.mock('../app/WorkspaceDataProvider', () => ({
  useWorkspace: () => ({
    sessions: [
      {
        id: 's-1',
        provider: 'opencode',
        model: null,
        title: 'Real session',
        status: 'review',
        files: 2,
        additions: 3,
        deletions: 1,
        note: '',
      },
    ],
  }),
}));

vi.mock('./agents/useAgentFacts', () => ({
  useAgentFacts: () => ({
    loading: false,
    error: null,
    agents: [
      {
        id: 'fluid',
        label: 'Fluid Agent (selected provider)',
        kind: 'agent',
        group: 'agents',
        detail: 'v0.1.0 · process/server',
        meta: ['permissions: process:spawn, network:out'],
        selected: false,
      },
    ],
    languages: [
      {
        id: 'pharo-static',
        label: 'Pharo (Tonel)',
        kind: 'language',
        group: 'languages',
        detail: 'static Tonel provider',
        meta: ['languages: pharo'],
        selected: false,
      },
    ],
    llms: [
      {
        id: 'claude',
        label: 'Claude',
        kind: 'llm provider',
        group: 'llm',
        detail: 'Detected on this machine',
        meta: ['source: default', 'path: /usr/local/bin/claude'],
        selected: true,
      },
    ],
    general: null,
    accounts: [],
    accountsLoading: false,
    forgeError: null,
    reloadAccounts: () => undefined,
  }),
}));

const render = (): string =>
  renderToStaticMarkup(
    <MemoryRouter>
      <AgentsPage embedded />
    </MemoryRouter>,
  );

describe('agents tab', () => {
  it('renders server facts and keeps the workspace sessions', () => {
    const html = render();
    expect(html).toContain('Real session');
    expect(html).toContain('Fluid Agent (selected provider)');
    expect(html).toContain('process/server');
    expect(html).toContain('process:spawn, network:out');
    expect(html).toContain('static Tonel provider');
    expect(html).toContain('/usr/local/bin/claude');
    expect(html).toContain('Connect GitHub');
    expect(html).toContain('Connect GitLab');
  });

  it('offers to delete each recorded session, and to clear them all', () => {
    const html = render();
    expect(html).toContain('Delete Real session from agent memory');
    expect(html).toContain('Clear all');
    expect(html).toContain('Conversations');
  });

  it('drops the invented catalogue, model names and local trust selector', () => {
    const html = render();
    for (const invented of [
      'get_matrix',
      'propose_tag',
      'deepseek',
      'sonnet',
      'image stopped',
      'not-running',
      'Trust mode',
      'propose-first',
    ]) {
      expect(html).not.toContain(invented);
    }
    expect(html).toContain('descriptors served by the running agent server');
    expect(html).toContain('No tools are served by this server.');
    expect(html).toContain('/api/tools');
    expect(html).toContain('Demo mode: no forge accounts are available');
  });
});
