import type { NavMarkName } from './NavMark';

export interface NavItem {
  to: string;
  label: string;
  mark: NavMarkName;
  end?: boolean;
  badge?: number;
  badgeTone?: 'danger' | 'violet';
}

export interface NavCounts {
  changedFiles: number;
  proposedTags: number;
}

/** Stage rail: describe (Home), work (Board), review. Settings sits at the bottom of the rail. */
export function stageItems({ changedFiles }: NavCounts): NavItem[] {
  return [
    { to: '/', label: 'Home', mark: 'now', end: true },
    { to: '/board', label: 'Board', mark: 'tasks' },
    { to: '/review', label: 'Review', mark: 'changes', badge: changedFiles, badgeTone: 'danger' },
  ];
}

export const settingsItem: NavItem = { to: '/settings', label: 'Settings', mark: 'settings' };

/** Rarely used destinations, grouped under the More item. */
export function moreItems({ proposedTags }: NavCounts): NavItem[] {
  return [
    { to: '/code', label: 'Code', mark: 'code' },
    { to: '/tags', label: 'Tags', mark: 'tags', badge: proposedTags, badgeTone: 'violet' },
    { to: '/teams', label: 'Teams', mark: 'teams' },
  ];
}

/** True when the route belongs to a More destination, so the More item shows as current. */
export function isMoreRoute(pathname: string): boolean {
  return ['/code', '/tags', '/teams'].some((base) => pathname === base || pathname.startsWith(`${base}/`));
}

/** On phones Settings lives inside More, so More must show as current there too. */
export function isPhoneMoreRoute(pathname: string): boolean {
  return isMoreRoute(pathname) || pathname === '/settings' || pathname.startsWith('/settings/');
}

export interface ReviewTab {
  to: string;
  label: string;
}

export const reviewTabs: ReviewTab[] = [
  { to: 'changes', label: 'Changes' },
  { to: 'structure', label: 'Structure' },
  { to: 'analysis', label: 'Session analysis' },
];

/** Old object-type routes and where they now live; the query string is kept so scopes survive. */
export const legacyRedirects: Record<string, string> = {
  '/changes': '/review/changes',
  '/structure': '/review/structure',
  '/analysis': '/review/analysis',
  '/tasks': '/board',
};
