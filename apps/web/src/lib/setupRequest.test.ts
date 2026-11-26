import { describe, expect, it } from 'vitest';
import { setupGuidedInputSchema } from '@fluid-coding/contracts';
import { buildSetupRequest } from './setupRequest';

const guided = (over: Record<string, unknown> = {}) =>
  setupGuidedInputSchema.parse({ name: 'fluid', root: '~/dev/fluid', ...over });

describe('buildSetupRequest', () => {
  it('rejects a guided request without name or root', () => {
    const result = buildSetupRequest('guided', guided({ name: ' ' }), '');
    expect(result).toEqual({
      ok: false,
      message: 'Enter a project name and root path before proposing.',
    });
  });

  it('builds a guided request', () => {
    const result = buildSetupRequest('guided', guided(), '');
    expect(result.ok && result.request.mode).toBe('guided');
  });

  it('rejects empty chat text', () => {
    expect(buildSetupRequest('chat', guided(), '  ').ok).toBe(false);
  });

  it('keeps only name, root, trust and provider for chat', () => {
    const result = buildSetupRequest('chat', guided({ languages: ['rust'] }), 'project x at /a');
    expect(result.ok).toBe(true);
    if (result.ok && result.request.mode === 'chat') {
      expect(result.request.guided?.languages).toEqual([]);
      expect(result.request.text).toBe('project x at /a');
    }
  });
});
