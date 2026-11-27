import type { ChatTurn, ToolActivity } from '@fluid-coding/contracts';

/** The one-object answer contract (`{ "messages": … }`) is not shown while it streams: the settled
 *  answer replaces it, so a reader never sees raw JSON. */
export function isAnswerContract(text: string): boolean {
  const trimmed = text.trimStart();
  return trimmed.startsWith('{') || trimmed.startsWith('```');
}

/** The text a turn shows right now: settled turns show their answer, pending turns show the text
 *  streamed so far, minus any part that is the answer contract. */
export function visibleMessages(turn: ChatTurn): string[] {
  if (!turn.pending) return turn.messages;
  return turn.messages.filter((message) => message.trim() !== '' && !isAnswerContract(message));
}

/** One line for the collapsed tool list: the count, and what is still running or has failed. */
export function toolSummary(tools: readonly ToolActivity[]): string {
  const count = `${tools.length} tool call${tools.length === 1 ? '' : 's'}`;
  const running = tools.find((tool) => tool.status === 'running');
  if (running) return `${count} · running ${running.name}`;
  const failed = tools.filter((tool) => tool.status === 'failed').length;
  return failed > 0 ? `${count} · ${failed} failed` : count;
}

export function toolStatusLabel(status: ToolActivity['status']): string {
  return status === 'running' ? 'running' : status === 'failed' ? 'failed' : 'done';
}
