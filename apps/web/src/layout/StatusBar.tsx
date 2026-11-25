import { useEffect, useState } from 'react';
import { apiMode, generation, getJson } from '../api/client';
import { parseHealth, type HealthSnapshot } from '../app/health';
import { repo } from '../mock/data';

export function StatusBar() {
  const [health, setHealth] = useState<HealthSnapshot | null>(null);

  useEffect(() => {
    if (apiMode !== 'server') return;
    let active = true;
    getJson<unknown>('/health').then(
      (value) => {
        if (active) setHealth(parseHealth(value));
      },
      () => {
        if (active) setHealth(null);
      },
    );
    return () => {
      active = false;
    };
  }, []);

  const online = health !== null;
  const source =
    health !== null
      ? health.dataSource === 'real'
        ? 'real project'
        : 'demo data'
      : apiMode === 'mock'
        ? 'mock data'
        : 'server';

  return (
    <footer className="status-bar" aria-label="Workspace status">
      <div className="status-group">
        <span className="status-item">
          <span
            className={`status-dot ${online ? 'is-online' : 'is-offline'}`}
            aria-hidden="true"
          />
          fluid-server · {online ? 'online' : 'offline'}
        </span>
        <span className="status-item">{source}</span>
        <span className="status-item">
          index <b>{repo.index}</b>
        </span>
        <span className="status-item">generation {health?.generation ?? generation}</span>
      </div>
      <div className="status-group">
        {health !== null && health.warnings.length > 0 ? (
          <span className="status-item" title={health.warnings.join('\n')}>
            index warnings · {health.warnings.length}
          </span>
        ) : null}
        <span className="status-item">mcp · 8 tools</span>
        <span className="status-item">ts · indexed</span>
        <span className="status-item status-mode">{apiMode === 'mock' ? 'local demo' : 'server'}</span>
        <span className="status-item">FAF budget · 150 KB</span>
      </div>
    </footer>
  );
}
