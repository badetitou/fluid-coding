import { generation, apiMode } from '../api/client';
import { repo } from '../mock/data';

export function StatusBar() {
  return (
    <footer className="status-bar" aria-label="Workspace status">
      <div className="status-group">
        <span className="status-item">
          <span className="status-dot is-offline" aria-hidden="true" />
          fluid-server · offline
        </span>
        <span className="status-item">mock data</span>
        <span className="status-item">
          index <b>{repo.index}</b>
        </span>
        <span className="status-item">generation {generation}</span>
      </div>
      <div className="status-group">
        <span className="status-item">mcp · 8 tools</span>
        <span className="status-item">ts · indexed</span>
        <span className="status-item status-mode">{apiMode === 'mock' ? 'local demo' : 'server'}</span>
        <span className="status-item">FAF budget · 150 KB</span>
      </div>
    </footer>
  );
}
