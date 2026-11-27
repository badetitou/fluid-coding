import { useWorkspace } from '../app/WorkspaceDataProvider';
import { DockToggle } from './DockToggle';
import { ForgeLink } from './ForgeLink';
import { ProjectSwitcher } from './ProjectSwitcher';
import { ReviewSelector } from './ReviewSelector';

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
        <ReviewSelector />
      </div>
      <div className="topbar-meta">
        <DockToggle open={dockOpen} onToggle={onToggleDock} />
      </div>
    </header>
  );
}
