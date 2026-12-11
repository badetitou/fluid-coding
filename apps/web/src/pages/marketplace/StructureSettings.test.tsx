import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { StructureSettings } from './StructureSettings';

describe('StructureSettings', () => {
  it('warns that showing every node may be slow on large models', () => {
    expect(renderToStaticMarkup(<StructureSettings />)).toContain('Large models may be slow');
  });

  it('is locked until the saved settings have loaded, so it cannot save over an unknown value', () => {
    // Server rendering runs no effects: the settings are still unloaded, so the switch is disabled.
    expect(renderToStaticMarkup(<StructureSettings />)).toMatch(/aria-checked="false"[^>]*disabled|disabled[^>]*aria-checked="false"/);
  });
});
