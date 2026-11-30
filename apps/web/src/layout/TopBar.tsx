import type { Ref } from 'react';
import { useWorkspace } from '../app/WorkspaceDataProvider';
import { DockToggle } from './DockToggle';
import { ForgeLink } from './ForgeLink';
import { ProjectSwitcher } from './ProjectSwitcher';
import { ReviewSelector } from './ReviewSelector';

interface TopBarProps {
  dockOpen: boolean;
  onToggleDock: () => void;
  dockToggleRef?: Ref<HTMLButtonElement>;
}

export function TopBar({ dockOpen, onToggleDock, dockToggleRef }: TopBarProps) {
  const { repo } = useWorkspace();
  return (
    <header className="topbar">
      <div className="topbar-repo">
        <ProjectSwitcher />
        <ForgeLink remoteUrl={repo.remoteUrl} />
        <ReviewSelector />
      </div>
      <div className="topbar-meta">
        <DockToggle open={dockOpen} onToggle={onToggleDock} buttonRef={dockToggleRef} />
      </div>
    </header>
  );
}
