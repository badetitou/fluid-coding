import { useRef } from 'react';
import { Link } from 'react-router-dom';
import { apiMode, type ApiMode } from '../api/client';
import type { WorkspaceData } from '../data/workspace';
import { dotClass, serviceLabel, sourceLabel, statusFacts, warningLabel } from './statusModel';

interface StatusBarViewProps {
  workspace: WorkspaceData;
  mode: ApiMode;
  refreshing: boolean;
  refreshError: string | null;
  onRefresh: () => void;
}

/** Presentational status bar: every item either navigates, expands the facts or reloads the server. */
export function StatusBarView({
  workspace,
  mode,
  refreshing,
  refreshError,
  onRefresh,
}: StatusBarViewProps) {
  const panel = useRef<HTMLDetailsElement>(null);
  const { health, generation, warnings } = workspace;
  const facts = statusFacts({ health, generation, source: workspace.source, mode });
  const openPanel = () => {
    if (panel.current) panel.current.open = true;
  };
  const closePanel = () => {
    if (panel.current) panel.current.open = false;
  };

  return (
    <footer className="status-bar" aria-label="Workspace status">
      <div className="status-group">
        <details className="status-details" ref={panel}>
          <summary className="status-item status-trigger" title="Show the facts reported by fluid-server">
            <span className={`status-dot ${dotClass(health)}`} aria-hidden="true" />
            {serviceLabel(health, mode)}
          </summary>
          <div className="status-panel">
            <div className="status-panel-head">
              <strong>Workspace facts</strong>
              <span>
                {health
                  ? `from /api/health · contract ${health.contract}`
                  : apiMode === 'mock' && mode === 'mock'
                    ? 'no server in local demo mode'
                    : 'waiting for /api/health'}
              </span>
            </div>
            <dl className="status-facts">
              {facts.map((fact) => (
                <div className="status-fact" key={fact.label}>
                  <dt>{fact.label}</dt>
                  <dd>{fact.value}</dd>
                </div>
              ))}
            </dl>
            {warnings.length > 0 ? (
              <>
                <p className="status-panel-label">Index warnings</p>
                <ul className="status-warnings">
                  {warnings.map((warning, index) => (
                    <li key={`${index}-${warning}`}>{warning}</li>
                  ))}
                </ul>
              </>
            ) : (
              <p className="status-panel-empty">No index warnings.</p>
            )}
            <div className="status-panel-actions">
              <Link to="/setup" onClick={closePanel}>
                Reconfigure this project
              </Link>
              {mode === 'server' ? (
                <button type="button" className="btn btn-small" disabled={refreshing} onClick={onRefresh}>
                  {refreshing ? 'Refreshing…' : 'Refresh from server'}
                </button>
              ) : null}
            </div>
            {refreshError ? (
              <p className="status-panel-error" role="alert">
                {refreshError}
              </p>
            ) : null}
          </div>
        </details>
        <Link className="status-item status-link" to="/setup" title="Change the connected project">
          {sourceLabel(workspace.source, mode)}
        </Link>
        {health ? (
          <Link className="status-item status-link" to="/code" title="Open the indexed code map">
            {health.symbols} symbols · {health.cells} cells
          </Link>
        ) : null}
      </div>
      <div className="status-group">
        {warnings.length > 0 ? (
          <button
            type="button"
            className="status-item status-link status-warning"
            onClick={openPanel}
            title="Show the index warnings"
          >
            {warningLabel(warnings.length)}
          </button>
        ) : null}
        {mode === 'server' ? (
          <button
            type="button"
            className="status-item status-link status-refresh"
            onClick={onRefresh}
            disabled={refreshing}
            title="Reload the workspace from the Rust server"
          >
            {refreshing ? 'Refreshing…' : '↻ Refresh'}
          </button>
        ) : null}
      </div>
    </footer>
  );
}
