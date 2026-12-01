import type { ChatSessionSummary } from '@fluid-coding/contracts';

// Pure rules for the Conversations panel: it has no selected conversation and never shares an
// active id with the dock (ADR-0038 / ADR-0045). A summary carries the only running fact it needs.

/**
 * The one conversation to frame: the newest summary still marked running. If several summaries are
 * stale, the newest one still wins, so at most one card can carry the beam.
 */
export function activeRunningConversationId(
  sessions: readonly ChatSessionSummary[],
): string | null {
  let active: ChatSessionSummary | null = null;
  for (const session of sessions) {
    if (!session.running) continue;
    if (active === null || session.updatedAt > active.updatedAt) active = session;
  }
  return active?.id ?? null;
}

/** The list needs a refresh only while at least one conversation is still writing. */
export function hasRunningConversation(sessions: readonly ChatSessionSummary[]): boolean {
  return sessions.some((session) => session.running);
}
