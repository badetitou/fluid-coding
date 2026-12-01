import { useEffect, useRef } from 'react';
import { Link } from 'react-router-dom';
import { apiMode, type ApiMode } from '../api/client';
import type { WorkspaceData } from '../data/workspace';
import { Disclosure } from '../components/Disclosure';
import { PairButton } from './PairButton';
import { dotClass, serviceLabel, shouldClosePanel, statusFacts, warningLabel } from './statusModel';

interface StatusBarViewProps {
  workspace: WorkspaceData;
  mode: ApiMode;
}

/** Presentational status bar: every item either navigates or expands the facts reported by the server. */
export function StatusBarView({ workspace, mode }: StatusBarViewProps) {
  const panel = useRef<HTMLDetailsElement>(null);
  const { health, generation, warnings } = workspace;
  const facts = statusFacts({ health, generation, source: workspace.source, mode });

  useEffect(() => {
    const onPointerDown = (event: PointerEvent) => {
      const details = panel.current;
      if (!details) return;
      const inside = event.target instanceof Node && details.contains(event.target);
      if (shouldClosePanel(details.open, inside)) details.open = false;
    };
    document.addEventListener('pointerdown', onPointerDown);
    return () => document.removeEventListener('pointerdown', onPointerDown);
  }, []);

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
          <summary className="status-item status-trigger" title="Show the workspace status">
            <span className={`status-dot ${dotClass(health)}`} aria-hidden="true" />
            {serviceLabel(health, mode)}
          </summary>
          <div className="status-panel">
            <Disclosure className="status-facts-details">
              <p className="status-panel-source">
                {health
                  ? `Reported by the server, contract ${health.contract}`
                  : apiMode === 'mock' && mode === 'mock'
                    ? 'No server in local demo mode'
                    : 'Waiting for the server'}
              </p>
              <dl className="status-facts">
                {facts.map((fact) => (
                  <div className="status-fact" key={fact.label}>
                    <dt>{fact.label}</dt>
                    <dd>{fact.value}</dd>
                  </div>
                ))}
              </dl>
            </Disclosure>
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
            </div>
          </div>
        </details>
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
      </div>
      <PairButton mode={mode} />
    </footer>
  );
}
