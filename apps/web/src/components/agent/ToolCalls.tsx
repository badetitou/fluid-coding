import type { ToolActivity } from '@fluid-coding/contracts';
import { canOpenTool, toolStatusLabel, toolSummary } from './activityModel';

interface ToolCallsProps {
  tools: ToolActivity[];
  /** Opens a sub-agent's run; absent where sub-agents cannot be opened. */
  onOpen?: (id: string) => void;
}

/** The tool calls of one run, collapsed under one line. Each call opens to show its output; a
 *  sub-agent call also opens its own run. */
export function ToolCalls({ tools, onOpen }: ToolCallsProps) {
  if (tools.length === 0) return null;
  return (
    <details className="tool-calls">
      <summary>{toolSummary(tools)}</summary>
      <ul>
        {tools.map((tool) => (
          <li key={tool.id} className="tool-row">
            <details className="tool-call" data-status={tool.status}>
              <summary>
                <span className="tool-name">{tool.name}</span>
                <code className="tool-input">{tool.summary}</code>
                <span className="tool-status">{toolStatusLabel(tool.status)}</span>
              </summary>
              {tool.output ? <pre>{tool.output}</pre> : <p className="tool-empty">No output yet.</p>}
            </details>
            {onOpen && canOpenTool(tool) ? (
              <button type="button" className="tool-open" onClick={() => onOpen(tool.id)}>
                Open sub-agent
              </button>
            ) : null}
          </li>
        ))}
      </ul>
    </details>
  );
}
