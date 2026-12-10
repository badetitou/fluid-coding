import { Button } from '@/components/ui/button';
import type { ToolActivity } from '@fluid-coding/contracts';
import { QuestionCard } from './QuestionCard';
import { canOpenTool, toolRowText, toolStatusLabel, toolSummary } from './activityModel';

interface ToolCallsProps {
  tools: ToolActivity[];
  /** Opens a sub-agent's run; absent where sub-agents cannot be opened. */
  onOpen?: (id: string) => void;
  /** The conversation a waiting question is answered in; without it questions are not shown. */
  conversationId?: string | null;
}

/** The tool calls of one run, collapsed under one line. Each call opens to show its output; a
 *  sub-agent call also opens its own run. */
export function ToolCalls({ tools, onOpen, conversationId }: ToolCallsProps) {
  if (tools.length === 0) return null;
  const waiting = conversationId
    ? tools.filter((tool) => tool.status === 'running' && tool.question)
    : [];
  return (
    <>
    <details className="tool-calls">
      <summary>{toolSummary(tools)}</summary>
      <ul>
        {tools.map((tool) => {
          const row = toolRowText(tool);
          return (
          <li key={tool.id} className="tool-row">
            <details className="tool-call" data-status={tool.status}>
              <summary>
                <span className="tool-name">{row.name}</span>
                <code className="tool-input">{row.summary}</code>
                <span className="tool-status">{toolStatusLabel(tool.status)}</span>
              </summary>
              {tool.output ? <pre>{tool.output}</pre> : <p className="tool-empty">No output yet.</p>}
            </details>
            {onOpen && canOpenTool(tool) ? (
              <Button type="button" variant="outline" size="xs" className="mt-1 text-info" onClick={() => onOpen(tool.id)}>
                Open sub-agent
              </Button>
            ) : null}
          </li>
          );
        })}
      </ul>
    </details>
    {conversationId ? waiting.map((tool) => tool.question
      ? <QuestionCard key={tool.question.id} conversationId={conversationId} question={tool.question} />
      : null) : null}
    </>
  );
}
