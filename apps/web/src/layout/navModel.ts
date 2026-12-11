import type { NavMarkName } from './NavMark';

export interface NavItem {
  to: string;
  label: string;
  mark: NavMarkName;
  end?: boolean;
  badge?: number;
  badgeTone?: 'danger';
}

export interface NavCounts {
  changedFiles: number;
}

/** Stage rail: describe (Home), work (Board), review. Settings sits at the bottom of the rail. */
export function stageItems({ changedFiles }: NavCounts): NavItem[] {
  return [
    { to: '/', label: 'Home', mark: 'now', end: true },
    { to: '/board', label: 'Board', mark: 'tasks' },
    { to: '/review', label: 'Review', mark: 'changes', badge: changedFiles, badgeTone: 'danger' },
    { to: '/ai-review', label: 'AI review', mark: 'ai' },
  ];
}

export const settingsItem: NavItem = { to: '/settings', label: 'Settings', mark: 'settings' };

/** Rarely used destinations, grouped under the More item. */
export function moreItems(): NavItem[] {
  return [
    { to: '/tags', label: 'Tags', mark: 'tags' },
    { to: '/plugins', label: 'Plugins', mark: 'plugins' },
  ];
}

/** True when the route belongs to a More destination, so the More item shows as current. */
export function isMoreRoute(pathname: string): boolean {
  return ['/tags', '/plugins'].some((base) => pathname === base || pathname.startsWith(`${base}/`));
}

/** Old object-type routes and where they now live; the query string is kept so scopes survive. */
export const legacyRedirects: Record<string, string> = {
  '/changes': '/review/changes',
  '/analysis': '/ai-review/session-analysis',
  '/tasks': '/board',
  // The map is a review tab now (ADR-0081); the old /map bookmark lands on it.
  '/map': '/review/architectural-map',
};
