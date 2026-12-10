import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { ViewShell } from './ViewShell';
import type { ViewToggleSetting } from './viewSetting';

// No DOM environment in this package: static markup covers the shell's structure and settings list.

const noop = () => undefined;
const toggle = (overrides: Partial<ViewToggleSetting> = {}): ViewToggleSetting => ({
  kind: 'toggle',
  id: 'edges',
  label: 'Edges',
  checked: true,
  onChange: noop,
  ...overrides,
});

describe('ViewShell', () => {
  it('draws no title of its own, only the summary and the actions it is given', () => {
    const html = renderToStaticMarkup(
      <ViewShell summary="3 changed files" actions={<button type="button">Run again</button>}>
        <p>body</p>
      </ViewShell>,
    );
    expect(html).not.toContain('<h1');
    expect(html).not.toContain('<h2');
    expect(html).toContain('3 changed files');
    expect(html).toContain('Run again');
    expect(html).toContain('<p>body</p>');
  });

  it('draws nothing above the body when a view has no summary or actions', () => {
    expect(renderToStaticMarkup(<ViewShell><p>body</p></ViewShell>)).not.toContain('<header');
  });

  it('lists the declared settings inline in the header while they are few', () => {
    const html = renderToStaticMarkup(
      <ViewShell settings={[toggle(), toggle({ id: 'overlay', label: 'Impact overlay', checked: false })]}>
        <p>body</p>
      </ViewShell>,
    );
    expect(html).toContain('<header');
    expect(html).toContain('role="group" aria-label="View settings"');
    expect(html.indexOf('Edges')).toBeLessThan(html.indexOf('view-body'));
    expect(html).not.toContain('View options');
    expect(html).toContain('role="switch"');
    expect(html).toContain('Edges');
    expect(html).toContain('Impact overlay');
    expect(html).toContain('aria-checked="true"');
  });

  it('folds too many settings into the View options dropdown', () => {
    const many = [toggle(), toggle({ id: 'b', label: 'B' }), toggle({ id: 'c', label: 'C', checked: false }), toggle({ id: 'd', label: 'D' })];
    const html = renderToStaticMarkup(
      <ViewShell settings={many}>
        <p>body</p>
      </ViewShell>,
    );
    expect(html).toContain('View options');
    expect(html).toContain('>3<');
    expect(html).not.toContain('aria-label="View settings"');
    // The switches live in a popover that is closed (and not rendered) until opened.
    expect(html).not.toContain('role="switch"');
  });

  it('disables a setting it is told to, with the reason', () => {
    const html = renderToStaticMarkup(
      <ViewShell settings={[toggle({ checked: false, disabled: true, reason: 'Nothing changed to overlay' })]}>
        <p>body</p>
      </ViewShell>,
    );
    expect(html).toContain('disabled=""');
    expect(html).toContain('aria-checked="false"');
    expect(html).toContain('title="Nothing changed to overlay"');
  });

  it('has no options control when a view declares no settings', () => {
    expect(renderToStaticMarkup(<ViewShell><p>body</p></ViewShell>)).not.toContain('View settings');
  });

  it('marks the section busy only when the body is', () => {
    expect(renderToStaticMarkup(<ViewShell busy><p>body</p></ViewShell>)).toContain('aria-busy="true"');
    expect(renderToStaticMarkup(<ViewShell><p>body</p></ViewShell>)).not.toContain('aria-busy');
  });
});
