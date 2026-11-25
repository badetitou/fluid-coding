import { NavLink } from 'react-router-dom';
import { tags } from '../mock/data';

interface NavItem {
  to: string;
  label: string;
  mark: string;
  end?: boolean;
  badge?: number;
  badgeTone?: 'danger' | 'violet';
}

const proposed = tags.filter((tag) => tag.status === 'proposed').length;

const items: NavItem[] = [
  { to: '/', label: 'Now', mark: 'now', end: true },
  { to: '/structure', label: 'Structure', mark: 'structure' },
  { to: '/code', label: 'Code', mark: 'code' },
  { to: '/changes', label: 'Changes', mark: 'changes', badge: 3, badgeTone: 'danger' },
  { to: '/tags', label: 'Tags', mark: 'tags', badge: proposed, badgeTone: 'violet' },
  { to: '/tasks', label: 'Tasks', mark: 'tasks' },
  { to: '/agents', label: 'Agents', mark: 'agents', badge: 1, badgeTone: 'danger' },
  { to: '/setup', label: 'Setup', mark: 'settings' },
  { to: '/settings', label: 'Settings', mark: 'settings' },
];

export function NavRail() {
  return (
    <nav className="nav-rail" aria-label="Primary">
      <NavLink to="/" className="rail-brand" aria-label="fluid-coding home">
        <span className="brand-glyph" aria-hidden="true">
          fl
        </span>
      </NavLink>
      <ul className="nav-list">
        {items.map((item) => (
          <li key={item.to}>
            <NavLink
              to={item.to}
              end={item.end}
              className="nav-item"
              title={item.label}
            >
              <span className={`nav-mark mark-${item.mark}`} aria-hidden="true" />
              <span className="nav-label">{item.label}</span>
              {item.badge ? (
                <span className={`nav-badge is-${item.badgeTone ?? 'danger'}`}>{item.badge}</span>
              ) : null}
            </NavLink>
          </li>
        ))}
      </ul>
      <div className="rail-spacer" />
      <span className="rail-meta" aria-hidden="true">
        v0 · local
      </span>
    </nav>
  );
}
