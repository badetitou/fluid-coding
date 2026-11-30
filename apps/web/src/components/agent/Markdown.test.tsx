import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { Markdown } from './Markdown';

describe('Markdown', () => {
  it('renders headings, lists, emphasis, inline and fenced code as elements', () => {
    const html = renderToStaticMarkup(<Markdown source={'## Plan\n\n- **one**\n- use `x`\n\n```\nlet a = 1;\n```'} />);
    expect(html).toContain('<h3>Plan</h3>');
    expect(html).toContain('<ul><li><strong>one</strong></li><li>use <code>x</code></li></ul>');
    expect(html).toContain('<pre><code>let a = 1;</code></pre>');
  });

  it('renders numbered lists from their first number', () => {
    expect(renderToStaticMarkup(<Markdown source={'2. b\n3. c'} />)).toContain('<ol start="2">');
  });

  it('opens web links in a new window without a referrer or opener', () => {
    const html = renderToStaticMarkup(<Markdown source={'[docs](https://example.com)'} />);
    expect(html).toContain('<a href="https://example.com/" target="_blank" rel="noopener noreferrer">docs</a>');
  });

  it('escapes raw HTML so no element or attribute reaches the page', () => {
    const html = renderToStaticMarkup(<Markdown source={'<img src=x onerror="alert(1)"><script>bad()</script>'} />);
    expect(html).not.toContain('<img');
    expect(html).not.toContain('<script');
    expect(html).toContain('&lt;img');
    expect(html).toContain('&lt;script&gt;');
  });

  it('marks the last block with the streaming modifier only while streaming', () => {
    expect(renderToStaticMarkup(<Markdown source="text" streaming />)).toContain('chat-markdown--streaming');
    expect(renderToStaticMarkup(<Markdown source="text" />)).not.toContain('chat-markdown--streaming');
  });
});
