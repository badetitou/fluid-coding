import { apiMode } from '../../api/client';
import { GitHubConnect } from '../../components/GitHubConnect';
import { Panel } from '../../components/Panel';
import { Pill } from '../../components/Pill';
import type { ForgeFact } from './model';

interface ForgeAccountsPanelProps {
  accounts: ForgeFact[];
  loading: boolean;
  error: string | null;
  onConnected: () => void;
}

/** Reuses the Tasks device-flow component; this panel only displays server facts. */
export function ForgeAccountsPanel({
  accounts,
  loading,
  error,
  onConnected,
}: ForgeAccountsPanelProps) {
  return (
    <Panel title="Forge accounts" subtitle="device-flow sign-in; tokens stay on the server">
      {loading ? (
        <p className="agent-empty" role="status">
          Loading forge accounts…
        </p>
      ) : accounts.length === 0 ? (
        <p className="agent-empty">
          {error
            ? 'Forge accounts could not be loaded; see the error below.'
            : apiMode === 'mock'
              ? 'Demo mode: no forge accounts are available; connecting needs the server.'
              : 'No forge account connected yet. Sign in below.'}
        </p>
      ) : (
        <ul className="provider-fact-list">
          {accounts.map((account) => (
            <li
              key={`${account.kind}:${account.username}`}
              className="provider-fact"
              data-kind={account.kind}
            >
              <div className="provider-fact-head">
                <strong>{account.label}</strong>
                <Pill tone="muted">{account.kind}</Pill>
              </div>
              <p className="provider-fact-detail">
                {account.username} · {account.authMethod}
              </p>
            </li>
          ))}
        </ul>
      )}
      {error ? <p className="task-error">{error}</p> : null}
      <div className="task-connect">
        <GitHubConnect kind="github" onConnected={onConnected} />
        <GitHubConnect kind="gitlab" onConnected={onConnected} />
      </div>
    </Panel>
  );
}
