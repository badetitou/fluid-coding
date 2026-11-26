import { useState } from 'react';
import { PageHeader } from '../components/PageHeader';
import { Panel } from '../components/Panel';
import { Pill } from '../components/Pill';
import { SessionList } from '../components/SessionList';
import { Metric } from '../components/Metric';
import { useWorkspace } from '../app/WorkspaceDataProvider';
import { useToolCatalog } from '../hooks/useToolCatalog';
import { ForgeAccountsPanel } from './agents/ForgeAccountsPanel';
import { ProviderList } from './agents/ProviderList';
import { activeSessionCount, detectedProviderCount } from './agents/model';
import { useAgentFacts } from './agents/useAgentFacts';
import { ChatHistoryPanel } from './agents/ChatHistoryPanel';
import { SessionsActions } from './agents/SessionsActions';
import { useSessionRemoval } from './agents/useSessionRemoval';
import './agents/agents.css';

interface AgentsPageProps {
  embedded?: boolean;
}

export function AgentsPage({ embedded = false }: AgentsPageProps) {
  const { sessions, remove, clear, error: removalError } = useSessionRemoval(useWorkspace().sessions);
  const facts = useAgentFacts();
  const { tools, error: toolsError } = useToolCatalog();
  const [selectedIds, setSelectedIds] = useState<string[]>([]);
  const activeSessions = activeSessionCount(sessions);
  const writeTools = tools.filter((tool) => tool.access === 'write').length;
  const toggleSession = (id: string) =>
    setSelectedIds((current) =>
      current.includes(id) ? current.filter((item) => item !== id) : [...current, id],
    );
  const emptyText = (what: string) =>
    facts.error ? 'Facts unavailable; see the error above.' : `No ${what} returned by the server.`;

  return (
    <div className={embedded ? 'agents-settings' : 'page'}>
      {embedded ? null : (
        <PageHeader
          title="Agents are guests"
          actions={
            <div className="header-pills">
              <Pill tone="accent" dot>
                {activeSessions} active
              </Pill>
              <Pill tone="muted">{facts.agents.length} agent manifests</Pill>
              <Pill tone="muted">{tools.length} tools</Pill>
            </div>
          }
        />
      )}

      {facts.error ? <p className="task-error">{facts.error}</p> : null}
      {toolsError ? <p className="task-error">Tool catalogue unavailable: {toolsError}</p> : null}

      <div className="metric-strip">
        <Metric label="sessions" value={sessions.length} detail={`${activeSessions} non-idle`} />
        <Metric label="agents" value={facts.agents.length} detail="manifests from the server" />
        <Metric label="languages" value={facts.languages.length} detail="static providers" />
        <Metric
          label="detected CLIs"
          value={detectedProviderCount(facts.general)}
          detail="General settings"
        />
        <Metric label="tools" value={tools.length} detail={`${writeTools} write · /api/tools`} />
      </div>

      <div className="agents-layout">
        <div className="agents-main">
          <Panel
            title="Sessions"
            subtitle="review queue · working tree"
            actions={
              <SessionsActions
                selectedIds={selectedIds}
                canClear={sessions.length > 0}
                onClear={clear}
              />
            }
            flush
          >
            {removalError ? <p className="task-error">{removalError}</p> : null}
            <SessionList
              sessions={sessions}
              selectedIds={selectedIds}
              onToggle={toggleSession}
              onDelete={remove}
            />
          </Panel>

          <ChatHistoryPanel />

          <Panel
            title="Tools"
            subtitle="descriptors served by the running agent server"
            actions={<Pill tone="muted">{writeTools} write</Pill>}
            flush
          >
            {!toolsError && tools.length === 0 ? (
              <p className="panel-note">No tools are served by this server.</p>
            ) : null}
            <ul className="tool-grid">
              {tools.map((tool) => (
                <li key={tool.name} className="tool-card" data-access={tool.access}>
                  <div className="tool-title">
                    <code className="tool-name">{tool.name}</code>
                    <Pill tone={tool.access === 'write' ? 'violet' : 'muted'}>{tool.access}</Pill>
                  </div>
                  <p className="tool-summary">{tool.summary}</p>
                  {tool.params ? <code className="tool-params">{tool.params}</code> : null}
                </li>
              ))}
            </ul>
          </Panel>

          <ProviderList
            title="Agent plugins"
            subtitle="GET /api/agents/plugins"
            loading={facts.loading}
            facts={facts.agents}
            empty={emptyText('agent manifests')}
          />
          <ProviderList
            title="Language plugins"
            subtitle="GET /api/languages/plugins"
            loading={facts.loading}
            facts={facts.languages}
            empty={emptyText('language manifests')}
          />
        </div>

        <aside className="agents-side">
          <ProviderList
            title="LLM providers"
            subtitle="General settings · detected and path"
            loading={facts.loading}
            facts={facts.llms}
            empty={emptyText('LLM providers')}
          />
          <ForgeAccountsPanel
            accounts={facts.accounts}
            loading={facts.accountsLoading}
            error={facts.forgeError}
            onConnected={facts.reloadAccounts}
          />
        </aside>
      </div>
    </div>
  );
}
