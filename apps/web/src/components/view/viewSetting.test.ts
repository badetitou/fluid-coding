import { describe, expect, it } from 'vitest';
import { MAX_INLINE_SETTINGS, activeSettings, settingsLayout, type ViewToggleSetting } from './viewSetting';

const noop = () => undefined;
const toggle = (id: string, checked = true): ViewToggleSetting => ({ kind: 'toggle', id, label: id, checked, onChange: noop });

describe('settingsLayout', () => {
  it('keeps a few settings inline in the header', () => {
    expect(settingsLayout([])).toBe('inline');
    expect(settingsLayout([toggle('a'), toggle('b'), toggle('c')])).toBe('inline');
  });

  it('folds the settings into the menu once there are more than fit a row', () => {
    const many = Array.from({ length: MAX_INLINE_SETTINGS + 1 }, (_unused, index) => toggle(`s${index}`));
    expect(settingsLayout(many)).toBe('menu');
  });
});

describe('activeSettings', () => {
  it('counts the settings that are on', () => {
    expect(activeSettings([toggle('a'), toggle('b', false)])).toBe(1);
    expect(activeSettings([])).toBe(0);
  });
});
