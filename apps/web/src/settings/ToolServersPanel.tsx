import { useEffect, useState } from 'react';
import type { ToolServersView } from '@fluid-coding/contracts';
import { toolServersView } from '../api/toolServers';
import { Panel } from '../components/Panel';
import { errorMessage } from '../lib/agentWorkbench';
import { RepoList } from './RepoList';
import { SettingsError, SettingsNote } from './parts';

interface ToolServersListProps {
  view: ToolServersView | null;
  error: string | null;
}

/** Read-only: the servers come from the Tools plugins; they are changed by installing a plugin. */
export function ToolServersList({ view, error }: ToolServersListProps) {
  if (error) return <SettingsError>Could not read tool servers: {error}</SettingsError>;
  if (!view) return <SettingsNote>Reading tool servers…</SettingsNote>;
  return (
    <>
      {view.refusal ? (
        <SettingsError>A run would be refused: {view.refusal}</SettingsError>
      ) : null}
      {view.servers.length === 0 ? (
        <SettingsNote>No tool server is enabled for this project.</SettingsNote>
      ) : (
        <RepoList
          rows={view.servers.map((server) => ({
            key: `${server.pluginId}:${server.name}`,
            name: server.name,
            detail: server.command,
            extra: `plugin ${server.pluginId}`,
          }))}
        />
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
