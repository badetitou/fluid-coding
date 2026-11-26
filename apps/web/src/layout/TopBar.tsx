import { useWorkspace } from '../app/WorkspaceDataProvider';
import { DockToggle } from './DockToggle';
import { ForgeLink } from './ForgeLink';
import { ProjectSwitcher } from './ProjectSwitcher';

interface TopBarProps {
  dockOpen: boolean;
  onToggleDock: () => void;
}

export function TopBar({ dockOpen, onToggleDock }: TopBarProps) {
  const { repo } = useWorkspace();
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
        <DockToggle open={dockOpen} onToggle={onToggleDock} />
      </div>
    </header>
  );
}
