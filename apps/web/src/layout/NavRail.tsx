import { NavLink } from 'react-router-dom';
import type { RailPosition } from '@fluid-coding/contracts';
import { cn } from '@/lib/utils';
import { useWorkspace } from '../app/WorkspaceDataProvider';
import { MoreMenu } from './MoreMenu';
import { NavMark } from './NavMark';
import { navBadge, navCell, navItem, navLabel, navList, navRail, railSpacer } from './navStyles';
import { type NavItem, settingsItem, stageItems } from './navModel';

function NavItemLink({ item, className }: { item: NavItem; className?: string }) {
  return (
    <li className={cn(navCell, className)}>
      <NavLink to={item.to} end={item.end} className={({ isActive }) => navItem(isActive)} title={item.label}>
        <NavMark name={item.mark} />
        <span className={navLabel}>{item.label}</span>
        {item.badge ? <span className={navBadge(item.badgeTone ?? 'danger')}>{item.badge}</span> : null}
      </NavLink>
    </li>
  );
}

export function NavRail({ railPosition = 'left' }: { railPosition?: RailPosition }) {
  const ws = useWorkspace();
  const counts = { changedFiles: ws.fileChanges.length };
  return (
    <nav className={navRail(railPosition)} aria-label="Primary">
      <ul className={navList}>
        {stageItems(counts).map((item) => <NavItemLink key={item.to} item={item} />)}
        <MoreMenu railPosition={railPosition} />
      </ul>
      <div className={railSpacer} />
      <ul className={navList}>
        {/* Settings moves into the More menu on a phone, where the bar has four slots. */}
        <NavItemLink item={settingsItem} className="max-[720px]:hidden" />
      </ul>
    </nav>
  );
}
