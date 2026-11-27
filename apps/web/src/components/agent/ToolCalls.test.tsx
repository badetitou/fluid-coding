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
});
