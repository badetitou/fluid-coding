import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { TooltipProvider } from './ui/tooltip';
import { RunCounters } from './RunCounters';
import { RunTimeline } from './RunTimeline';

describe('RunCounters', () => {
  it('names each counter and hides zeros', () => {
    const html = renderToStaticMarkup(<TooltipProvider><RunCounters tools={{ total: 1, searches: 12, edits: 0 }} /></TooltipProvider>);
    expect(html).toContain('aria-label="12 searches"');
    expect(html).toContain('aria-label="1 tool call"');
    expect(renderToStaticMarkup(<RunCounters tools={{ total: 0, searches: 0, edits: 0 }} />)).toBe('');
  });
});

describe('RunTimeline', () => {
  const steps = [
    { label: 'Read a.ts', at: new Date(Date.now() - 125_000).toISOString(), kind: 'search' as const },
    { label: 'Edit a.ts', at: new Date().toISOString(), kind: 'edit' as const },
  ];
  it('highlights the newest step only while live', () => {
    expect(renderToStaticMarkup(<RunTimeline steps={steps} live />)).toContain('data-current="true"');
    expect(renderToStaticMarkup(<RunTimeline steps={steps} live={false} />)).not.toContain('data-current');
  });
  it('shows relative ages', () => {
    const html = renderToStaticMarkup(<RunTimeline steps={steps} live={false} />);
    expect(html).toContain('2m ago');
    expect(html).toContain('>now<');
  });
});

describe('RunTimeline steps', () => {
  it('renders no empty time element when a step time is unreadable', () => {
    const html = renderToStaticMarkup(<RunTimeline steps={[{ label: 'read a', at: '', kind: 'search' }]} live={false} />);
    expect(html).toContain('read a');
    expect(html).not.toContain('<time');
  });

  it('formats big counters with grouping in the label too', () => {
    const html = renderToStaticMarkup(<TooltipProvider><RunCounters tools={{ total: 12345, searches: 0, edits: 0 }} /></TooltipProvider>);
    expect(html).toContain(`aria-label="${new Intl.NumberFormat().format(12345)} tool calls"`);
  });
});
