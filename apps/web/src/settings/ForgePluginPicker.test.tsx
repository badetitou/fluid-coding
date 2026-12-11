import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { mockGeneralView } from '../lib/settingsMock';
import { ForgePluginPicker } from './ForgePluginPicker';

const noop = () => undefined;

describe('forge plugin picker', () => {
  it('renders nothing while only the built-ins serve the providers', () => {
    const { forgePlugins } = mockGeneralView();
    expect(renderToStaticMarkup(<ForgePluginPicker choices={forgePlugins} onChange={noop} />)).toBe(
      '',
    );
  });

  it('offers the plugins of a provider that more than one plugin serves', () => {
    const [github, gitlab] = mockGeneralView().forgePlugins;
    if (!github || !gitlab) throw new Error('mock providers missing');
    const served = { ...github, plugins: [...github.plugins, { id: 'refforge', label: 'Ref forge' }] };
    const html = renderToStaticMarkup(
      <ForgePluginPicker choices={[served, gitlab]} onChange={noop} />,
    );
    expect(html).toContain('>Plugins</h2>');
    expect(html).toContain('Forge plugin for GitHub');
    expect(html).not.toContain('Forge plugin for GitLab');
  });

  it('reports a chosen plugin that cannot serve', () => {
    const [github] = mockGeneralView().forgePlugins;
    if (!github) throw new Error('mock provider missing');
    const broken = { ...github, selected: 'gone', error: 'the forge plugin gone is not installed' };
    const html = renderToStaticMarkup(<ForgePluginPicker choices={[broken]} onChange={noop} />);
    // The selected value is shown in the trigger even when the registry no longer lists it.
    expect(html).toContain('gone (not available)');
    expect(html).toContain('is not installed');
  });
});
