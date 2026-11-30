import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { ToolCalls } from './ToolCalls';

describe('ToolCalls', () => {
  it('renders nothing without tool calls', () => {
    expect(renderToStaticMarkup(<ToolCalls tools={[]} />)).toBe('');
  });

  it('collapses the calls under one summary and keeps each output behind its own details', () => {
    const html = renderToStaticMarkup(<ToolCalls tools={[{
      id: 't1', name: 'Bash', summary: 'cargo test', status: 'done', output: 'test result: ok',
    }]} />);
    expect(html).toContain('<details class="tool-calls">');
    expect(html).toContain('1 tool call');
    expect(html).toContain('<code class="tool-input">cargo test</code>');
    expect(html).toContain('<pre>test result: ok</pre>');
  });

  it('offers to open a sub-agent call only when a handler is given', () => {
    const tools = [{ id: 't1', name: 'Task', summary: 'Find it', status: 'running' as const }];
    expect(renderToStaticMarkup(<ToolCalls tools={tools} />)).not.toContain('Open sub-agent');
    expect(renderToStaticMarkup(<ToolCalls tools={tools} onOpen={() => undefined} />))
      .toContain('Open sub-agent');
  });

  it('keeps tool output as plain text, with no Markdown interpretation (#143)', () => {
    const html = renderToStaticMarkup(<ToolCalls tools={[{
      id: 't1', name: 'Bash', summary: 'cat notes', status: 'done', output: '**not bold** [x](https://a.test)',
    }]} />);
    expect(html).toContain('<pre>**not bold** [x](https://a.test)</pre>');
    expect(html).not.toContain('<strong>');
    expect(html).not.toContain('<a ');
  });
});
