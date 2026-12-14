/** Where a conversation lands when it opens: on the linked message when it is in view, else on the newest. */
export type Landing = { kind: 'latest' } | { kind: 'message'; key: string };

/** The message a link names wins when that message is among the conversation's messages; otherwise the newest. */
export function chooseLanding(linkedKey: string | null | undefined, keys: readonly string[]): Landing {
  if (linkedKey && keys.includes(linkedKey)) return { kind: 'message', key: linkedKey };
  return { kind: 'latest' };
}

export interface ScrollMetrics {
  scrollTop: number;
  clientHeight: number;
  scrollHeight: number;
}

/** Within `slack` pixels of the end counts as the bottom: the user is following the conversation. */
export function isNearBottom(metrics: ScrollMetrics, slack = 24): boolean {
  return metrics.scrollHeight - metrics.scrollTop - metrics.clientHeight <= slack;
}
