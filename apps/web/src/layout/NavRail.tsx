import { NavLink } from 'react-router-dom';
import { useWorkspace } from '../app/WorkspaceDataProvider';
import { NavMark, type NavMarkName } from './NavMark';

interface NavItem {
  to: string;
  label: string;
  mark: NavMarkName;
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

/** Bottom group, in rail order: Teams sits directly above the Settings gear. */
export const bottomNavItems: NavItem[] = [
  { to: '/teams', label: 'Teams', mark: 'teams' },
  { to: '/settings', label: 'Settings', mark: 'settings' },
];

/** Static nav for tests and docs; the rail itself uses counts from the loaded workspace. */
export const navItems: NavItem[] = navItemsFor({ changedFiles: 0, proposedTags: 0 });

function NavItemLink({ item }: { item: NavItem }) {
  return (
    <li>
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
        {bottomNavItems.map((item) => <NavItemLink key={item.to} item={item} />)}
      </ul>
    </nav>
  );
}
