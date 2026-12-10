import { Link } from 'react-router-dom';
import { apiMode, type ApiMode } from '../api/client';
import { Disclosure } from '../components/Disclosure';
import type { WorkspaceData } from '../data/workspace';
import { statusFacts } from './statusModel';

interface StatusPanelProps {
  workspace: WorkspaceData;
  mode: ApiMode;
  onNavigate: () => void;
}

/** Body of the status popover: the facts the server reported, the index warnings, and the reconfigure link. */
export function StatusPanel({ workspace, mode, onNavigate }: StatusPanelProps) {
  const { health, warnings } = workspace;
  const facts = statusFacts({ health, source: workspace.source, mode });
  return (
    <div className="grid gap-3 text-sm">
      <Disclosure>
        <p className="m-0 text-muted-foreground">
          {health
            ? `Reported by the server, contract ${health.contract}`
            : apiMode === 'mock' && mode === 'mock'
              ? 'No server in local demo mode'
              : 'Waiting for the server'}
        </p>
        <dl className="m-0 grid grid-cols-1 gap-x-4.5 gap-y-1 sm:grid-cols-2">
          {facts.map((fact) => (
            <div className="flex min-w-0 justify-between gap-2.5" key={fact.label}>
              <dt className="text-muted-foreground">{fact.label}</dt>
              <dd className="m-0 truncate text-foreground" title={fact.value}>{fact.value}</dd>
            </div>
          ))}
        </dl>
      </Disclosure>
      {warnings.length > 0 ? (
        <div>
          <p className="m-0 mb-1 text-warning">Index warnings</p>
          <ul className="m-0 grid list-disc gap-0.5 pl-4 break-words">
            {warnings.map((warning, index) => (
              <li key={`${index}-${warning}`}>{warning}</li>
            ))}
          </ul>
        </div>
      ) : (
        <p className="m-0 text-muted-foreground">No index warnings.</p>
      )}
      <div className="flex items-center justify-between gap-3 border-t border-line-soft pt-2.5">
        <Link
          to="/setup"
          onClick={onNavigate}
          className="rounded-sm text-primary outline-none hover:underline focus-visible:ring-[3px] focus-visible:ring-ring/50"
        >
          Reconfigure this project
        </Link>
      </div>
    </div>
  );
}
