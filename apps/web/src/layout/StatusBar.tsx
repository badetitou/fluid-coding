import { apiMode } from '../api/client';
import { useWorkspace } from '../app/WorkspaceDataProvider';

const sourceLabel = { real: 'real project', demo: 'demo data', mock: 'mock data' } as const;

export function StatusBar() {
  const ws = useWorkspace();

  return (
    <footer className="status-bar" aria-label="Workspace status">
      <div className="status-group">
        <span className="status-item">
          <span className="status-dot is-online" aria-hidden="true" />
          fluid-server · online
        </span>
        <span className="status-item">{sourceLabel[ws.source]}</span>
        {ws.index !== null ? (
          <span className="status-item">
            index <b>{ws.index}</b>
          </span>
        ) : null}
        <span className="status-item">generation {ws.generation}</span>
      </div>
      <div className="status-group">
        {ws.warnings.length > 0 ? (
          <span className="status-item" title={ws.warnings.join('\n')}>
            index warnings · {ws.warnings.length}
          </span>
        ) : null}
        <span className="status-item status-mode">{apiMode === 'mock' ? 'local demo' : 'server'}</span>
        <span className="status-item">FAF budget · 150 KB</span>
      </div>
    </footer>
  );
}
