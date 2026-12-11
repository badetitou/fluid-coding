import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { ShowAllNodesSwitch } from './ShowAllNodesSwitch';

const base = { disabled: false, error: null, onChange: () => undefined };

describe('ShowAllNodesSwitch', () => {
  it('reflects the saved choice in the switch state and labels it in text', () => {
    const on = renderToStaticMarkup(<ShowAllNodesSwitch {...base} checked />);
    expect(on).toContain('aria-checked="true"');
    expect(on).toContain('Show all nodes');
    expect(renderToStaticMarkup(<ShowAllNodesSwitch {...base} checked={false} />)).toContain('aria-checked="false"');
  });

  it('is locked while a save runs or before the settings load', () => {
    expect(renderToStaticMarkup(<ShowAllNodesSwitch {...base} checked disabled />)).toContain('disabled');
  });

  it('shows a failed save beside the switch instead of hiding it', () => {
    const html = renderToStaticMarkup(<ShowAllNodesSwitch {...base} checked={false} error="PUT failed" />);
    expect(html).toContain('role="alert"');
    expect(html).toContain('PUT failed');
  });
});
