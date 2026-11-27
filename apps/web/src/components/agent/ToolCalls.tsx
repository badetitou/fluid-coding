import type { ToolActivity } from '@fluid-coding/contracts';
import { toolStatusLabel, toolSummary } from './activityModel';

/** The tool calls of one run, collapsed under one line. Each call opens to show its output. */
export function ToolCalls({ tools }: { tools: ToolActivity[] }) {
  if (tools.length === 0) return null;
  return (
    <details className="tool-calls">
      <summary>{toolSummary(tools)}</summary>
      <ul>
        {tools.map((tool) => (
          <li key={tool.id}>
            <details className="tool-call" data-status={tool.status}>
              <summary>
                <span className="tool-name">{tool.name}</span>
                <code className="tool-input">{tool.summary}</code>
                <span className="tool-status">{toolStatusLabel(tool.status)}</span>
              </summary>
              {tool.output ? <pre>{tool.output}</pre> : <p className="tool-empty">No output yet.</p>}
            </details>
          </li>
        ))}
      </ul>
    </details>
  );
}
