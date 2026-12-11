import { useState } from 'react';
import { PageHeader } from '../components/PageHeader';
import { Panel } from '../components/Panel';
import { Pill } from '../components/Pill';
import { SessionList } from '../components/SessionList';
import { Metric } from '../components/Metric';
import { useWorkspace } from '../app/WorkspaceDataProvider';
import { ToolServersPanel } from '../settings/ToolServersPanel';
import { ForgeAccountsPanel } from './agents/ForgeAccountsPanel';
import { ProviderList } from './agents/ProviderList';
import { activeSessionCount, detectedProviderCount } from './agents/model';
import { useAgentFacts } from './agents/useAgentFacts';
import { ChatHistoryPanel } from './agents/ChatHistoryPanel';
import { SessionsActions } from './agents/SessionsActions';
import { useSessionRemoval } from './agents/useSessionRemoval';

interface AgentsPageProps {
  embedded?: boolean;
}

export function AgentsPage({ embedded = false }: AgentsPageProps) {
  const { sessions, remove, clear, error: removalError } = useSessionRemoval(useWorkspace().sessions);
  const facts = useAgentFacts();
  const [selectedIds, setSelectedIds] = useState<string[]>([]);
  const activeSessions = activeSessionCount(sessions);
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
            </div>
          }
        />
      )}

      {facts.error ? <p className="m-0 text-sm text-destructive" role="alert">{facts.error}</p> : null}

      <div className="grid grid-cols-[repeat(auto-fit,minmax(190px,1fr))] gap-3">
        <Metric label="sessions" value={sessions.length} detail={`${activeSessions} non-idle`} />
        <Metric label="agents" value={facts.agents.length} detail="manifests from the server" />
        <Metric
          label="detected CLIs"
          value={detectedProviderCount(facts.general)}
          detail="General settings"
        />
      </div>

      <div className="grid items-start gap-4 lg:grid-cols-[minmax(0,1.4fr)_minmax(270px,0.8fr)]">
        <div className="grid min-w-0 gap-3.5">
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
            {removalError ? <p className="m-0 px-3.5 py-2 text-sm text-destructive" role="alert">{removalError}</p> : null}
            <SessionList
              sessions={sessions}
              selectedIds={selectedIds}
              onToggle={toggleSession}
              onDelete={remove}
            />
          </Panel>

          <ChatHistoryPanel />

          <ToolServersPanel />

          <ProviderList
            title="Agent plugins"
            subtitle="GET /api/agents/plugins"
            loading={facts.loading}
            facts={facts.agents}
            empty={emptyText('agent manifests')}
          />
        </div>

        <aside className="grid min-w-0 gap-3.5">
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
