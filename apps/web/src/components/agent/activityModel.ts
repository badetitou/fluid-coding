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

/** One step of a transcript, in the order the agent produced it: a text segment, or the tool calls
 *  made between two segments. `index` is the segment's place in the messages. */
export type TranscriptBlock =
  | { kind: 'text'; index: number; text: string }
  | { kind: 'tools'; tools: ToolActivity[] };

/** Places each tool call after the text segments that came before it (its `position`), so the
 *  transcript reads in the order the agent worked. A position past the last segment goes last. */
export function transcriptBlocks(messages: readonly string[], tools: readonly ToolActivity[]): TranscriptBlock[] {
  const groups = new Map<number, ToolActivity[]>();
  for (const tool of tools) {
    const anchor = Math.min(Math.max(tool.position ?? 0, 0), messages.length);
    groups.set(anchor, [...(groups.get(anchor) ?? []), tool]);
  }
  const blocks: TranscriptBlock[] = [];
  for (let index = 0; index <= messages.length; index += 1) {
    const group = groups.get(index);
    if (group) blocks.push({ kind: 'tools', tools: group });
    if (index < messages.length) blocks.push({ kind: 'text', index, text: messages[index] ?? '' });
  }
  return blocks;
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
