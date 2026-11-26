import { useState } from 'react';
import { Link } from 'react-router-dom';
import { PageHeader } from '../components/PageHeader';
import { Panel } from '../components/Panel';
import { Pill } from '../components/Pill';
import { SessionList } from '../components/SessionList';
import { Metric } from '../components/Metric';
import { useWorkspace } from '../app/WorkspaceDataProvider';
import { useToolCatalog } from '../hooks/useToolCatalog';
import { analysisHref } from '../lib/analysisUrl';

interface AgentsPageProps {
  embedded?: boolean;
}

export function AgentsPage({ embedded = false }: AgentsPageProps) {
  const { sessions } = useWorkspace();
  const { tools, error } = useToolCatalog();
  const [selectedIds, setSelectedIds] = useState<string[]>([]);
  const activeSessions = sessions.filter((session) => session.status !== 'idle').length;
  const writeTools = tools.filter((tool) => tool.access === 'write').length;
  const toggleSession = (id: string) =>
    setSelectedIds((current) =>
      current.includes(id) ? current.filter((item) => item !== id) : [...current, id],
    );

  return (
    <div className={embedded ? 'agents-settings' : 'page'}>
      {embedded ? null : <PageHeader
        title="Agents are guests"
        actions={
          <div className="header-pills">
            <Pill tone="accent" dot>
              {activeSessions} active
            </Pill>
            <Pill tone="muted">{tools.length} tools</Pill>
          </div>
        }
      />}

      <div className="metric-strip">
        <Metric label="sessions" value={sessions.length} detail={`${activeSessions} non-idle`} />
        <Metric label="tools" value={tools.length} detail={`${writeTools} write`} />
        <Metric label="source" value="server" detail="GET /api/tools" />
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
            title="Tools"
            subtitle="descriptors served by the running agent server"
            actions={<Pill tone="muted">{writeTools} write</Pill>}
            flush
          >
            {error ? <p className="panel-note">Tool catalogue unavailable: {error}</p> : null}
            {!error && tools.length === 0 ? (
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
        </div>
      </div>
    </div>
  );
}
