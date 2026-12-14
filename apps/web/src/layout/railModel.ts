import type { NeedsYouItem, Now } from '@fluid-coding/contracts';
import { navTarget } from '../pages/now/model';

export const COUNT_CAP = 99;
export const TITLE_MAX = 60;

export type RailAction = 'answer' | 'open';

export interface RailFacts {
  running: number;
  waiting: number;
  /** A question from an agent waits on the user (a `question` item of the server's `needsYou` list). */
  asking: boolean;
  first: NeedsYouItem | null;
}

/** The status bar's words when an agent's question waits for an answer. */
export const NEEDS_YOU_LABEL = 'an agent needs you';

/** Counts a number for display; above the cap it reads "99+". */
export function capCount(count: number): string {
  return count > COUNT_CAP ? `${COUNT_CAP}+` : String(count);
}

export function truncate(text: string, max = TITLE_MAX): string {
  const clean = text.replace(/\s+/g, ' ').trim();
  const points = Array.from(clean);
  return points.length <= max ? clean : `${points.slice(0, max - 1).join('').trimEnd()}…`;
}

export function railFacts(now: Now | null): RailFacts {
  if (!now) return { running: 0, waiting: 0, asking: false, first: null };
  return {
    running: now.fleet.items.filter((agent) => agent.runState === 'running').length,
    waiting: now.needsYou.count,
    asking: now.needsYou.items.some((item) => item.kind === 'question'),
    first: now.needsYou.items[0] ?? null,
  };
}

/** Full text of an item: a question reads as the question, a patch as its summary. */
export function itemText(item: NeedsYouItem): string {
  if (item.kind === 'question') return item.question || item.title;
  if (item.kind === 'patch') return item.summary;
  return item.title;
}

/** The one inline action: a question opens its conversation; a patch or task opens the page `navTarget` names. */
export function actionFor(item: NeedsYouItem): { action: RailAction; label: string } {
  if (item.kind === 'question') return { action: 'answer', label: 'Answer' };
  return { action: 'open', label: 'Open' };
}

export function runningLabel(running: number): string {
  return `${capCount(running)} ${running === 1 ? 'agent' : 'agents'} running`;
}

export function waitingLabel(waiting: number): string {
  return `${capCount(waiting)} waiting on you`;
}

export type RailStatus = 'loading' | 'ready' | 'stale' | 'unavailable';

/** Error keeps the last data (stale); with none the rail says it is unavailable. */
export function railStatus(now: Now | null, loading: boolean, error: string | null): RailStatus {
  if (error) return now ? 'stale' : 'unavailable';
  return loading && !now ? 'loading' : 'ready';
}

export interface RailDispatcher {
  handoff(detail: { conversationId: string }): void;
  navigate(path: string): void;
}

/** Runs the inline action of an item: the dock event for a question, the shared `navTarget` path otherwise. */
export function dispatchAction(action: RailAction, item: NeedsYouItem, dispatcher: RailDispatcher, now: Now | null = null): void {
  if (action === 'answer' && item.kind === 'question') dispatcher.handoff({ conversationId: item.sessionId });
  else dispatcher.navigate(navTarget(item, now).path);
}
