import { generation, apiMode } from '../api/client';
import { repo } from '../mock/data';

interface TopBarProps {
  dockOpen: boolean;
  onToggleDock: () => void;
}

export function TopBar({ dockOpen, onToggleDock }: TopBarProps) {
  return (
    <header className="topbar">
      <div className="topbar-repo">
        <span className="repo-mark" aria-hidden="true" />
        <span className="repo-owner">{repo.owner} /</span>
        <strong className="repo-name">{repo.name}</strong>
        <span className="branch-pill" title={`${repo.ahead} commits ahead of ${repo.base}`}>
          <span className="branch-glyph" aria-hidden="true" />
          {repo.branch}
          <span className="branch-ahead">+{repo.ahead}</span>
        </span>
      </div>
      <div className="topbar-meta">
        <span className="topbar-gen" title="Index generation, bumped by every write">
          <span className="gen-dot" aria-hidden="true" />
          {generation}
        </span>
        <span className="topbar-index">
          index <b>{repo.index}</b>
        </span>
        <span className="topbar-mode">{apiMode}</span>
        <button
          type="button"
          className="btn btn-small dock-toggle"
          onClick={onToggleDock}
          aria-pressed={dockOpen}
          aria-controls="agent-dock"
          title={dockOpen ? 'Hide the agent dock' : 'Show the agent dock'}
        >
          <span className={`dock-glyph${dockOpen ? ' is-open' : ''}`} aria-hidden="true" />
          Agent
        </button>
      </div>
    </header>
  );
}
