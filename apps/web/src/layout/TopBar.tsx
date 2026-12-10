import { useWorkspace } from '../app/WorkspaceDataProvider';
import { DockToggle } from './DockToggle';
import { ForgeLink } from './ForgeLink';
import { ProjectSwitcher } from './ProjectSwitcher';
import { ReviewSelector } from './ReviewSelector';
import { topbar, topbarGroup } from './shellStyles';

interface TopBarProps {
  dockOpen: boolean;
  onToggleDock: () => void;
}

export function TopBar({ dockOpen, onToggleDock }: TopBarProps) {
  const { repo } = useWorkspace();
  return (
    <header className={topbar}>
      <div className={topbarGroup}>
        <ProjectSwitcher />
        <ForgeLink remoteUrl={repo.remoteUrl} />
        <ReviewSelector />
      </div>
      <div className={topbarGroup}>
        <DockToggle open={dockOpen} onToggle={onToggleDock} />
      </div>
    </header>
  );
}
