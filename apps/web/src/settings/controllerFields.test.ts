import { describe, expect, it } from 'vitest';
import { mockGeneralView } from '../lib/settingsMock';
import { initialGeneralState } from './autosave';
import { controllerFields } from './controllerFields';

describe('controllerFields', () => {
  it('is empty before settings load', () => {
    expect(controllerFields(null)).toMatchObject({ view: null, drafts: {}, defaultAgent: null });
  });

  it('exposes the loaded selection, drafts and theme', () => {
    const state = initialGeneralState(mockGeneralView());
    const fields = controllerFields(state);
    expect(fields.defaultAgent).toBe(state.defaultAgent);
    expect(fields.theme).toBe(state.theme);
    expect(fields.view).not.toBeNull();
  });
});
