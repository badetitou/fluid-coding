import { NavLink } from 'react-router-dom';
import { useWorkspace } from '../app/WorkspaceDataProvider';
import { MoreMenu } from './MoreMenu';
import { NavMark } from './NavMark';
import { type NavItem, settingsItem, stageItems } from './navModel';

function NavItemLink({ item, className }: { item: NavItem; className?: string }) {
  return (
    <li className={className}>
      <NavLink to={item.to} end={item.end} className="nav-item" title={item.label}>
        <NavMark name={item.mark} />
        <span className="nav-label">{item.label}</span>
        {item.badge ? (
          <span className={`nav-badge is-${item.badgeTone ?? 'danger'}`}>{item.badge}</span>
        ) : null}
      </NavLink>
    </li>
  );
}

export function NavRail() {
  const ws = useWorkspace();
  const counts = {
    changedFiles: ws.fileChanges.length,
    proposedTags: ws.tags.filter((tag) => tag.status === 'proposed').length,
  };
  return (
    <nav className="nav-rail" aria-label="Primary">
      <ul className="nav-list">
        {stageItems(counts).map((item) => <NavItemLink key={item.to} item={item} />)}
        <MoreMenu counts={counts} />
      </ul>
      <div className="rail-spacer" />
      <ul className="nav-list nav-list-bottom">
        <NavItemLink item={settingsItem} className="nav-settings" />
      </ul>
    </nav>
  );
}
