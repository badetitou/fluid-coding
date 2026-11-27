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

/** Tools that start a sub-agent. Their run opens even before the sub-agent has written anything. */
// Claude names it Task or Agent; opencode names it subagent (or task in older builds).
const SUBAGENT_TOOLS = new Set(['Task', 'Agent', 'subagent', 'task']);

export function canOpenTool(tool: ToolActivity): boolean {
  return Boolean(tool.run) || SUBAGENT_TOOLS.has(tool.name);
}

/** What the transcript shows at a breadcrumb path: the conversation at the root, or a sub-agent run
 *  reached by following tool ids. An id that no longer exists ends the path where it breaks. */
export interface RunView {
  path: string[];
  crumbs: string[];
  messages: string[];
  tools: ToolActivity[];
}

export function resolveRunView(turn: ChatTurn, path: string[], agent: string): RunView {
  let messages = visibleMessages(turn);
  let tools = turn.tools;
  const valid: string[] = [];
  const crumbs = [agent];
  for (const id of path) {
    const tool = tools.find((candidate) => candidate.id === id);
    if (!tool) break;
    valid.push(id);
    crumbs.push(tool.summary || tool.name);
    messages = (tool.run?.messages ?? []).filter((message) => message.trim() !== '');
    tools = tool.run?.tools ?? [];
  }
  return { path: valid, crumbs, messages, tools };
}
