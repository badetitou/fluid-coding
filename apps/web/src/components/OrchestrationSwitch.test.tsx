import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { OrchestrationSwitchView } from './OrchestrationSwitch';

const base = { checked: false, pending: false, error: null, onChange: () => undefined };

describe('OrchestrationSwitchView', () => {
  it('shows off and stacked with a label', () => {
    const off = renderToStaticMarkup(<OrchestrationSwitchView {...base} />);
    expect(off).toContain('aria-checked="false"');
    expect(off).toContain('Run sub-tasks one by one');
    expect(renderToStaticMarkup(<OrchestrationSwitchView {...base} checked />)).toContain('aria-checked="true"');
  });
  it('locks the switch and says so while saving', () => {
    const html = renderToStaticMarkup(<OrchestrationSwitchView {...base} pending />);
    expect(html).toContain('disabled');
    expect(html).toContain('Saving');
  });
  it('shows a failed save as an alert', () => {
    const html = renderToStaticMarkup(<OrchestrationSwitchView {...base} error="Could not save: offline" />);
    expect(html).toContain('role="alert"');
    expect(html).toContain('Could not save: offline');
  });
});
