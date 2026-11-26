import { useState } from 'react';
import { Link } from 'react-router-dom';
import { PageHeader } from '../components/PageHeader';
import { Panel } from '../components/Panel';
import { Pill } from '../components/Pill';
import { SessionList } from '../components/SessionList';
import { Metric } from '../components/Metric';
import {
  mcpToolCatalog,
  providerCatalog,
  trustModes,
  type TrustMode,
} from '../lib/agents';
import { useWorkspace } from '../app/WorkspaceDataProvider';
import { analysisHref } from '../lib/analysisUrl';

const writeTools = mcpToolCatalog.filter((tool) => tool.access === 'write').length;

interface AgentsPageProps {
  embedded?: boolean;
}

export function AgentsPage({ embedded = false }: AgentsPageProps) {
  const { sessions } = useWorkspace();
  const [trust, setTrust] = useState<TrustMode>('propose-first');
  const [selectedIds, setSelectedIds] = useState<string[]>([]);
  const activeSessions = sessions.filter((session) => session.status !== 'idle').length;
  const toggleSession = (id: string) =>
    setSelectedIds((current) =>
      current.includes(id) ? current.filter((item) => item !== id) : [...current, id],
    );

  return (
    <div className={embedded ? 'agents-settings' : 'page'}>
      {embedded ? null : <PageHeader
        eyebrow="agents · AgentPort + MCP"
        title="Agents are guests"
        actions={
          <div className="header-pills">
            <Pill tone="accent" dot>
              {activeSessions} active
            </Pill>
            <Pill tone="muted">{mcpToolCatalog.length} MCP tools</Pill>
          </div>
        }
      />}

      <div className="metric-strip">
        <Metric label="sessions" value={sessions.length} detail={`${activeSessions} non-idle`} />
        <Metric label="MCP tools" value={mcpToolCatalog.length} detail={`${writeTools} write`} />
        <Metric label="providers" value={providerCatalog.length} detail="one AgentPort" />
        <Metric label="trust" value={trustModes.find((mode) => mode.id === trust)?.label ?? trust} detail="prototype default" tone="warn" />
      </div>

      <div className="agents-layout">
        <div className="agents-main">
          <Panel
            title="Sessions"
            subtitle="review queue · working tree"
            actions={
              selectedIds.length ? (
                <Link className="text-link" to={analysisHref(selectedIds)}>
                  Analyser ({selectedIds.length})
                </Link>
              ) : null
            }
            flush
          >
            <SessionList sessions={sessions} selectedIds={selectedIds} onToggle={toggleSession} />
          </Panel>

          <Panel
            title="MCP tools"
            subtitle="same tools for in-app and external agents"
            actions={<Pill tone="muted">{writeTools} write</Pill>}
            flush
          >
            <ul className="tool-grid">
              {mcpToolCatalog.map((tool) => (
                <li key={tool.name} className="tool-card" data-access={tool.access}>
                  <div className="tool-title">
                    <code className="tool-name">{tool.name}</code>
                    <Pill tone={tool.access === 'write' ? 'violet' : 'muted'}>{tool.access}</Pill>
                  </div>
                  <p className="tool-summary">{tool.summary}</p>
                  <code className="tool-params">{tool.params}</code>
                </li>
              ))}
            </ul>
          </Panel>
        </div>

        <aside className="agents-side">
          <Panel title="Providers" subtitle="adapters behind AgentPort" flush>
            <ul className="provider-list">
              {providerCatalog.map((provider) => (
                <li key={provider.id} className="provider-row">
                  <span
                    className={`status-dot ${provider.status === 'connected' ? 'is-online' : 'is-offline'}`}
                    aria-hidden="true"
                  />
                  <div>
                    <strong>{provider.label}</strong>
                    <span>{provider.transport}</span>
                    <small>{provider.detail}</small>
                  </div>
                  <Pill tone={provider.status === 'connected' ? 'good' : 'muted'}>
                    {provider.status}
                  </Pill>
                </li>
              ))}
            </ul>
          </Panel>

          <Panel title="Trust mode" subtitle="applies to tags and patch writes">
            <div className="trust-grid">
              {trustModes.map((mode) => (
                <button
                  key={mode.id}
                  type="button"
                  className="trust-option"
                  aria-pressed={trust === mode.id}
                  onClick={() => setTrust(mode.id)}
                >
                  <strong>{mode.label}</strong>
                  <span>{mode.summary}</span>
                </button>
              ))}
            </div>
            <p className="panel-note">
              The default is still undecided. This prototype starts in propose-first and keeps every
              action local.
            </p>
          </Panel>
        </aside>
      </div>
    </div>
  );
}
