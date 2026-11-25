import { NavLink } from 'react-router-dom';
import { useWorkspace } from '../app/WorkspaceDataProvider';

interface NavItem {
  to: string;
  label: string;
  mark: string;
  end?: boolean;
  badge?: number;
  badgeTone?: 'danger' | 'violet';
}

interface NavCounts {
  changedFiles: number;
  proposedTags: number;
}

export function navItemsFor({ changedFiles, proposedTags }: NavCounts): NavItem[] {
  return [
    { to: '/', label: 'Now', mark: 'now', end: true },
    { to: '/structure', label: 'Structure', mark: 'structure' },
    { to: '/code', label: 'Code', mark: 'code' },
    {
      to: '/changes',
      label: 'Changes',
      mark: 'changes',
      badge: changedFiles,
      badgeTone: 'danger',
    },
    { to: '/tags', label: 'Tags', mark: 'tags', badge: proposedTags, badgeTone: 'violet' },
    { to: '/tasks', label: 'Tasks', mark: 'tasks' },
  ];
}

const settingsItem: NavItem = { to: '/settings', label: 'Settings', mark: 'settings' };

/** Static nav for tests and docs; the rail itself uses counts from the loaded workspace. */
export const navItems: NavItem[] = navItemsFor({ changedFiles: 0, proposedTags: 0 });

function NavItemLink({ item }: { item: NavItem }) {
  return (
    <li>
      <NavLink to={item.to} end={item.end} className="nav-item" title={item.label}>
        {item.mark === 'settings' ? (
          <svg className="nav-mark mark-settings" viewBox="0 0 24 24" aria-hidden="true">
            <path d="M12 8.2a3.8 3.8 0 1 0 0 7.6 3.8 3.8 0 0 0 0-7.6Z" />
            <path d="m19.1 13.4 1.3 1-.2 1.1-1.6.5a7.6 7.6 0 0 1-1 1.7l.3 1.7-.9.7-1.5-.8c-.6.3-1.2.5-1.9.7l-.7 1.5h-1.1l-.7-1.5a7.6 7.6 0 0 1-1.9-.7l-1.5.8-.9-.7.3-1.7a7.6 7.6 0 0 1-1-1.7l-1.6-.5-.2-1.1 1.3-1a7.8 7.8 0 0 1 0-2l-1.3-1 .2-1.1L6 8.8c.3-.6.6-1.2 1-1.7l-.3-1.7.9-.7 1.5.8c.6-.3 1.2-.5 1.9-.7l.7-1.5h1.1l.7 1.5c.7.2 1.3.4 1.9.7l1.5-.8.9.7-.3 1.7c.4.5.7 1.1 1 1.7l1.6.5.2 1.1-1.3 1a7.8 7.8 0 0 1 0 2Z" />
          </svg>
        ) : (
          <span className={`nav-mark mark-${item.mark}`} aria-hidden="true" />
        )}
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
  const items = navItemsFor({
    changedFiles: ws.fileChanges.length,
    proposedTags: ws.tags.filter((tag) => tag.status === 'proposed').length,
  });
  return (
    <nav className="nav-rail" aria-label="Primary">
      <ul className="nav-list">
        {items.map((item) => <NavItemLink key={item.to} item={item} />)}
      </ul>
      <div className="rail-spacer" />
      <span className="rail-meta" aria-hidden="true">
        v0 · local
      </span>
      <ul className="nav-list nav-list-bottom">
        <NavItemLink item={settingsItem} />
      </ul>
    </nav>
  );
}
