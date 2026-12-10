import { useWorkspace } from '../app/WorkspaceDataProvider';
import { DockToggle } from './DockToggle';
import { ForgeLink } from './ForgeLink';
import { ProjectSwitcher } from './ProjectSwitcher';
import { ReviewSelector } from './ReviewSelector';
import { cn } from '@/lib/utils';
import { topbar, topbarGroup } from './shellStyles';

interface TopBarProps {
  dockOpen: boolean;
  onToggleDock: () => void;
}

export function TopBar({ dockOpen, onToggleDock }: TopBarProps) {
  const { repo } = useWorkspace();
  return (
    // The `topbar` class is a hook, not styling: the macOS shell (crates/fluid-cli/src/native.rs) queries it to
    // let clicks on these controls pass the native drag strip.
    <header className={cn('topbar', topbar)}>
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
