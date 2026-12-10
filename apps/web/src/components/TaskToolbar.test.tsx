import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { TaskStatusStrip } from './TaskStatusStrip';
import { TaskToolbar } from './TaskToolbar';

const noop = () => undefined;

describe('TaskToolbar', () => {
  it('offers a labelled search and the four source filters with the current one on', () => {
    const html = renderToStaticMarkup(<TaskToolbar search="" onSearch={noop} source="github" onSource={noop} />);
    expect(html).toContain('aria-label="Search tasks"');
    for (const label of ['All', 'Local', 'GitHub', 'GitLab']) expect(html).toContain(`>${label}<`);
    expect(html).toMatch(/data-state="on"[^>]*>GitHub</);
  });
});

describe('TaskStatusStrip', () => {
  it('renders one alert per failed signal and nothing when both are fine', () => {
    expect(renderToStaticMarkup(<TaskStatusStrip checksError={null} runsError={null} />)).toBe('');
    const html = renderToStaticMarkup(<TaskStatusStrip checksError="down" runsError="slow" />);
    expect(html).toContain('CI status unavailable: down');
    expect(html).toContain('Agent states may be stale: slow');
  });
});
