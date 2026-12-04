import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { ToolServersList } from './ToolServersPanel';

describe('tool servers list', () => {
  it('lists each server with its command and plugin', () => {
    const html = renderToStaticMarkup(
      <ToolServersList
        view={{ servers: [{ pluginId: 'pharo', name: 'pharo', command: 'npx --yes @evref-bl/plexus' }] }}
        error={null}
      />,
    );
    expect(html).toContain('npx --yes @evref-bl/plexus');
    expect(html).toContain('plugin pharo');
  });

  it('says when none is enabled and shows the refusal a run would get', () => {
    const empty = renderToStaticMarkup(<ToolServersList view={{ servers: [] }} error={null} />);
    expect(empty).toContain('No tool server is enabled');
    const refused = renderToStaticMarkup(
      <ToolServersList view={{ servers: [], refusal: 'tool server `x`: `y` is not on PATH' }} error={null} />,
    );
    expect(refused).toContain('A run would be refused');
  });

  it('shows a load error instead of an empty list', () => {
    expect(renderToStaticMarkup(<ToolServersList view={null} error="down" />)).toContain('down');
  });
});
