import { Skeleton } from '@/components/ui/skeleton';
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
        <div className="grid gap-2" role="status">
          <span className="sr-only">Loading forge accounts…</span>
          <Skeleton className="h-12 w-full" />
        </div>
      ) : accounts.length === 0 ? (
        <p className="m-0 text-sm leading-normal text-muted-foreground">
          {error
            ? 'Forge accounts could not be loaded; see the error below.'
            : apiMode === 'mock'
              ? 'Demo mode: no forge accounts are available; connecting needs the server.'
              : 'No forge account connected yet. Sign in below.'}
        </p>
      ) : (
        <ul className="m-0 grid list-none gap-2 p-0">
          {accounts.map((account) => (
            <li
              key={`${account.kind}:${account.username}`}
              className="grid gap-1 rounded-lg border border-border/60 bg-card px-3 py-2.5"
              data-kind={account.kind}
            >
              <div className="flex flex-wrap items-center gap-2">
                <strong>{account.label}</strong>
                <Pill tone="muted">{account.kind}</Pill>
              </div>
              <p className="m-0 break-words text-xs text-foreground/80">
                {account.username} · {account.authMethod}
              </p>
            </li>
          ))}
        </ul>
      )}
      {error ? <p className="m-0 text-sm text-destructive" role="alert">{error}</p> : null}
      <div className="mt-3 flex flex-wrap items-center gap-2.5">
        <GitHubConnect kind="github" onConnected={onConnected} />
        <GitHubConnect kind="gitlab" onConnected={onConnected} />
      </div>
    </Panel>
  );
}
