import { renderToStaticMarkup } from 'react-dom/server';
import { MemoryRouter } from 'react-router-dom';
import { describe, expect, it } from 'vitest';
import ActivityPage from './ActivityPage';
import { ActivityRow } from './ActivityRow';

describe('ActivityPage', () => {
  it('asks for a session when none is selected', () => {
    const html = renderToStaticMarkup(<MemoryRouter><ActivityPage /></MemoryRouter>);
    expect(html).toContain('No session selected');
  });

  it('shows the loading state while a selected session loads', () => {
    const html = renderToStaticMarkup(<MemoryRouter initialEntries={['/?ids=c1']}><ActivityPage /></MemoryRouter>);
    expect(html).toContain('Loading activity');
  });

  it('draws a failed call in red with its error and time', () => {
    const html = renderToStaticMarkup(
      <ActivityRow
        railWidth={1}
        row={{ id: 't', depth: 0, agent: 'Builder', verb: 'ran', object: 'pnpm test', status: 'failed', failure: 'tool_error', startMs: 1_700_000_000_000, lanes: [{ lane: 0, start: true, end: true }] }}
      />,
    );
    expect(html).toContain('Builder');
    expect(html).toContain('pnpm test');
    expect(html).toContain('tool_error');
    expect(html).toContain('text-destructive');
    expect(html).toContain('tabular-nums');
  });
});
