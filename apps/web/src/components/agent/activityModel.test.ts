import { describe, expect, it } from 'vitest';
import type { ChatTurn, ToolActivity } from '@fluid-coding/contracts';
import { canOpenTool, isAnswerContract, resolveRunView, toolSummary, transcriptBlocks, visibleMessages } from './activityModel';

const turn = (overrides: Partial<ChatTurn>): ChatTurn => ({
  prompt: 'Fix the parser', agentSession: '', messages: [], patches: [], narrative: null,
  createdAt: '2026-11-27T09:02:40Z', pending: false, tools: [], attachments: [], ...overrides,
});

const tool = (overrides: Partial<ToolActivity>): ToolActivity => ({
  id: 't1', name: 'Read', summary: 'src/lib.rs', status: 'done', ...overrides,
});

describe('visibleMessages', () => {
  it('hides a streamed answer contract while the run is pending', () => {
    const pending = turn({ pending: true, messages: ['Let me look.', '{"messages": ["Done"]}'] });
    expect(visibleMessages(pending)).toEqual(['Let me look.']);
  });

  it('shows every message once the turn is settled', () => {
    const settled = turn({ messages: ['{not shown while pending}'] });
    expect(visibleMessages(settled)).toEqual(['{not shown while pending}']);
  });

  it('drops empty streamed fragments', () => {
    expect(visibleMessages(turn({ pending: true, messages: ['  ', 'Reading'] }))).toEqual(['Reading']);
  });
});

describe('isAnswerContract', () => {
  it('recognises the JSON object and a fenced block', () => {
    expect(isAnswerContract('  {"patches": []}')).toBe(true);
    expect(isAnswerContract('```json\n{}')).toBe(true);
    expect(isAnswerContract('The parser now handles ties.')).toBe(false);
  });
});

describe('toolSummary', () => {
  it('counts calls and names the one still running', () => {
    expect(toolSummary([tool({})])).toBe('1 tool call');
    expect(toolSummary([tool({}), tool({ id: 't2', name: 'Bash', status: 'running' })]))
      .toBe('2 tool calls · running Bash');
  });

  it('reports failures once nothing is running', () => {
    expect(toolSummary([tool({ status: 'failed' }), tool({ id: 't2' })])).toBe('2 tool calls · 1 failed');
  });
});

describe('resolveRunView', () => {
  const subAgent = tool({
    id: 'task-1', name: 'Task', summary: 'Find the parser',
    run: { messages: ['Searching.', ''], tools: [tool({ id: 'grep-1', name: 'Grep', summary: 'parse_file', run: {
      messages: ['Deeper.'], tools: [] } })] },
  });

  it('shows the conversation at the root', () => {
    const view = resolveRunView(turn({ messages: ['Done.'], tools: [subAgent] }), [], 'claude');
    expect(view).toEqual({ path: [], crumbs: ['claude'], messages: ['Done.'], tools: [subAgent] });
  });

  it('follows a breadcrumb path into nested sub-agents, labelled by their call', () => {
    const view = resolveRunView(turn({ tools: [subAgent] }), ['task-1', 'grep-1'], 'claude');
    expect(view.crumbs).toEqual(['claude', 'Find the parser', 'parse_file']);
    expect(view.messages).toEqual(['Deeper.']);
    expect(view.path).toEqual(['task-1', 'grep-1']);
  });

  it('ends the path where an id no longer exists', () => {
    const view = resolveRunView(turn({ tools: [subAgent] }), ['task-1', 'gone'], 'claude');
    expect(view.path).toEqual(['task-1']);
    expect(view.messages).toEqual(['Searching.']);
  });
});

describe('transcriptBlocks', () => {
  it('places each tool call after the text that came before it', () => {
    const blocks = transcriptBlocks(['First.', 'Second.', 'Answer.'], [
      tool({ id: 'a', position: 1 }),
      tool({ id: 'b', position: 2 }),
      tool({ id: 'c', position: 2 }),
    ]);
    expect(blocks).toEqual([
      { kind: 'text', index: 0, text: 'First.' },
      { kind: 'tools', tools: [tool({ id: 'a', position: 1 })] },
      { kind: 'text', index: 1, text: 'Second.' },
      { kind: 'tools', tools: [tool({ id: 'b', position: 2 }), tool({ id: 'c', position: 2 })] },
      { kind: 'text', index: 2, text: 'Answer.' },
    ]);
  });

  it('keeps calls with no position at the top, as older records do', () => {
    const blocks = transcriptBlocks(['Reply.'], [tool({ id: 'old' })]);
    expect(blocks[0]).toEqual({ kind: 'tools', tools: [tool({ id: 'old' })] });
  });

  it('puts a call past the last text segment after it', () => {
    const blocks = transcriptBlocks(['Only.'], [tool({ id: 'late', position: 5 })]);
    expect(blocks.map((block) => block.kind)).toEqual(['text', 'tools']);
  });
});

describe('canOpenTool', () => {
  it('opens sub-agent calls and any call that has a run', () => {
    expect(canOpenTool(tool({ name: 'Task' }))).toBe(true);
    expect(canOpenTool(tool({ name: 'Agent' }))).toBe(true);
    expect(canOpenTool(tool({ name: 'subagent' }))).toBe(true);
    expect(canOpenTool(tool({ name: 'Read' }))).toBe(false);
    expect(canOpenTool(tool({ name: 'Read', run: { messages: [], tools: [] } }))).toBe(true);
  });
});
