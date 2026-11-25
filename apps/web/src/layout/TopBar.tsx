import { apiMode } from '../api/client';
import { useWorkspace } from '../app/WorkspaceDataProvider';
import { ForgeLink } from './ForgeLink';
import { ProjectSwitcher } from './ProjectSwitcher';

interface TopBarProps {
  dockOpen: boolean;
  onToggleDock: () => void;
}

export function TopBar({ dockOpen, onToggleDock }: TopBarProps) {
  const ws = useWorkspace();
  const { repo } = ws;
  return (
    <header className="topbar">
      <div className="topbar-repo">
        <ProjectSwitcher />
        <ForgeLink remoteUrl={repo.remoteUrl} />
        {repo.branch !== null ? (
          <span
            className="branch-pill"
            title={repo.ahead !== null && repo.base !== null ? `${repo.ahead} commits ahead of ${repo.base}` : undefined}
          >
            <span className="branch-glyph" aria-hidden="true" />
            {repo.branch}
            {repo.ahead !== null ? <span className="branch-ahead">+{repo.ahead}</span> : null}
          </span>
        ) : null}
      </div>
      <div className="topbar-meta">
        <span className="topbar-gen" title="Index generation, bumped by every write">
          <span className="gen-dot" aria-hidden="true" />
          {ws.generation}
        </span>
        {ws.index !== null ? (
          <span className="topbar-index">
            index <b>{ws.index}</b>
          </span>
        ) : null}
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
          AI Chat
        </button>
      </div>
    </header>
  );
}
