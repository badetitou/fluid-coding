import { useEffect, useState } from 'react';
import type { ToolServersView } from '@fluid-coding/contracts';
import { toolServersView } from '../api/toolServers';
import { Panel } from '../components/Panel';
import { errorMessage } from '../lib/agentWorkbench';

interface ToolServersListProps {
  view: ToolServersView | null;
  error: string | null;
}

/** Read-only: the servers come from the Tools plugins; they are changed by installing a plugin. */
export function ToolServersList({ view, error }: ToolServersListProps) {
  if (error) return <p className="task-error" role="alert">Could not read tool servers: {error}</p>;
  if (!view) return <p className="settings-note">Reading tool servers…</p>;
  return (
    <>
      {view.refusal ? (
        <p className="task-error" role="alert">
          A run would be refused: {view.refusal}
        </p>
      ) : null}
      {view.servers.length === 0 ? (
        <p className="settings-note">No tool server is enabled for this project.</p>
      ) : (
        <ul className="settings-repo-list">
          {view.servers.map((server) => (
            <li key={`${server.pluginId}:${server.name}`}>
              <code>{server.name}</code>
              <span>{server.command}</span>
              <span>plugin {server.pluginId}</span>
            </li>
          ))}
        </ul>
      )}
    </>
  );
}

/** The MCP tool servers every agent run in the active project declares (ADR-0057, ADR-0064). */
export function ToolServersPanel() {
  const [view, setView] = useState<ToolServersView | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let active = true;
    toolServersView()
      .then((value) => active && setView(value))
      .catch((cause: unknown) => active && setError(errorMessage(cause)));
    return () => {
      active = false;
    };
  }, []);
  return (
    <Panel title="Tool servers" subtitle="declared to every agent run · from Tools plugins">
      <ToolServersList view={view} error={error} />
    </Panel>
  );
}
